//! ためる変更(タスク 7。WB-4・WB-9・WB-10・WB-14・WB-16・CE-9・CE-10・SR-18)。
//! 核なので `Source` だけを通す(SC-14)。形は docs/design.md。

use crate::i18n::Msg;
use crate::source::{
    content_hash, Edit, EditError, NewValue, RowId, SaveError, Source, Stamp, Value,
};
use std::collections::{BTreeMap, BTreeSet};

/// 直せなかった行と理由(表示用の短い日本語)。
#[derive(Debug, Clone, PartialEq)]
pub struct Skip {
    pub row: RowId,
    pub reason: String,
}

/// 保存の前の差分(WB-9)。1つの書く単位(`Source::unit`)ごと。external は「外で変更」の印(WB-16)。
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// 書く単位(Markdown では行そのもの)。
    pub row: RowId,
    /// 単位の中の、ためた変更のある行。
    pub rows: Vec<RowId>,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    pub external: bool,
}

/// 書く単位ごとの保存の結果。
#[derive(Debug)]
pub enum Outcome {
    Saved,
    Failed(SaveError),
    /// 外で変わって止めた(WB-4・WB-16)。
    Changed,
    /// 外で変わっていたが、ためたキーには触れていなかったので、今の内容を基準にして書いた(write-back.merge-other-keys)。
    Merged,
}

/// 書く単位の中の行ごとの直し。
type UnitEdits = Vec<(RowId, Vec<Edit>)>;

/// 外の変更と合わせて書いた結果: (書いた直し, 書く直前のバイト, 新しい基準)。
type Merged = (UnitEdits, Option<Vec<u8>>, Stamp);

/// 行の状態(基準と「外で変更」の印)。ためる変更が無い行は (None, false)。
#[derive(Debug, Clone, Copy, PartialEq)]
struct RowState {
    base: Option<Stamp>,
    external: bool,
}

const EMPTY: RowState = RowState {
    base: None,
    external: false,
};

/// 1手の中の1つのセルの前と後(None = ためていない)。
/// `read` は、そのセルを直し始めたときに読んでいた値(None = 分からない。Some(None) = キーが無かった)。
/// 当ててためた変更が新しくできたセルに覚え、外の変更と合わせられるかを見る(write-back.merge-other-keys)。
#[derive(Debug, Clone)]
struct CellChange {
    row: RowId,
    col: String,
    before: Option<NewValue>,
    after: Option<NewValue>,
    read: Option<Option<Value>>,
}

/// 1手の中の1つの行の状態の前と後。
#[derive(Debug, Clone)]
struct RowChange {
    row: RowId,
    before: RowState,
    after: RowState,
}

/// 保存で書いた行の、書く直前のためた変更(write-back.undo-save-pending: 保存を取り消すと、ためる変更に戻す)。
#[derive(Debug, Clone)]
struct Kept {
    row: RowId,
    cells: BTreeMap<String, NewValue>,
    /// 直し始めたときに読んでいた値(write-back.merge-other-keys)。
    orig: Vec<(String, Option<Value>)>,
}

/// 保存で書いた1つの書く単位(write-back.undo-save)。`before` は書く直前のバイト、`after` は書いたバイト。
/// どちらかが分からなければ(読めなかった・書いた直後に外で変わった)、その保存は取り消せない(断る)。
#[derive(Debug, Clone)]
struct Written {
    unit: RowId,
    rows: Vec<Kept>,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}

/// 取り消し・やり直しの1手(WB-10)。set・set_many・discard を同じに扱う。
/// `saved` が空でなければ、画面での保存の1手(write-back.undo-save。cells と rows は空)。
#[derive(Debug, Clone, Default)]
struct Step {
    cells: Vec<CellChange>,
    rows: Vec<RowChange>,
    saved: Vec<Written>,
}

impl Step {
    fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.rows.is_empty() && self.saved.is_empty()
    }

    fn drop_row(&mut self, row: &RowId) {
        self.cells.retain(|c| &c.row != row);
        self.rows.retain(|r| &r.row != row);
        self.saved.retain(|w| !w.rows.iter().any(|k| &k.row == row));
    }
}

/// 保存の取り消し・やり直しの結果(write-back.undo-save・write-back.redo-save)。単位は書く単位。
#[derive(Debug)]
pub enum SaveUndo {
    /// 全部の単位を書いた(書いた単位, その中の行)。
    Done(Vec<RowId>, Vec<RowId>),
    /// 外で変わった単位があったので、どれも書かずに断った(手は積みから外した。write-back.undo-save-external)。
    Changed(Vec<RowId>),
    /// 書けなかった(権限など)。書いた単位は元に戻してあり、手は積みに残す。戻せなかったときは手を外す。
    Failed(RowId, SaveError),
}

/// 一緒に入れる値(cell-edit.then): 直した値の文字 → 同じ行にためる値の並び。
pub type Follow = BTreeMap<String, Vec<FollowCell>>;

/// 一緒に入れる1つの値(cell-edit.then-set・cell-edit.then-if-empty)。
#[derive(Debug, Clone, PartialEq)]
pub struct FollowCell {
    pub col: String,
    pub value: NewValue,
    /// 真なら、入れる先の列が空のときだけ入れる。
    pub if_empty: bool,
}

/// ためる値が空か(cell-edit.then-if-empty: null・空の文字列・空のリスト・キーを消す)。
fn new_value_empty(v: &NewValue) -> bool {
    match v {
        NewValue::Null | NewValue::DeleteKey => true,
        NewValue::Str(s) => s.is_empty(),
        NewValue::List(l) => l.is_empty(),
        _ => false,
    }
}

/// 一緒に入れる値を引く鍵(直した値の文字)。文字・真偽・整数・日付の値だけ。
fn follow_key(v: &NewValue) -> Option<String> {
    match v {
        NewValue::Str(s) | NewValue::Date(s) => Some(s.clone()),
        NewValue::Bool(b) => Some(b.to_string()),
        NewValue::Int(n) => Some(n.to_string()),
        _ => None,
    }
}

/// ためる変更: (行, 列) → 新しい値、行ごとの基準、取り消しとやり直しの積み、外で変更の印。
#[derive(Debug, Default)]
pub struct Changes {
    cells: BTreeMap<RowId, BTreeMap<String, NewValue>>,
    states: BTreeMap<RowId, RowState>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// 利用者の手でやり直しの積みを消した回数(ノートの作成・削除のやり直しが古くなったかを画面が見る)。
    cleared: u64,
    /// 変えうる操作をした回数(stack.shared-pending: 並べたほかの表が、組み直すかを見る)。
    gen: u64,
    /// ためたセルを直し始めたときに読んでいた値(write-back.merge-other-keys)。無いセルは分からない(合わせない)。
    orig: BTreeMap<(RowId, String), Option<Value>>,
}

impl Changes {
    pub fn new() -> Changes {
        Changes::default()
    }

    /// 1手としてためる。読むだけのセル(Cell.lock)は Err(Skip)。その行に初めてためるとき、src.stamp を基準に取る(WB-4)。
    /// NewValue::Null で、キーの無いセルなら何もしない(SR-18)。
    pub fn set(
        &mut self,
        src: &dyn Source,
        row: &RowId,
        col: &str,
        v: NewValue,
    ) -> Result<(), Skip> {
        self.gen += 1;
        let mut bases = BTreeMap::new();
        let change = self.plan(src, row, col, Some(&v), &mut bases)?;
        self.commit(change.into_iter().collect(), bases, true);
        Ok(())
    }

    /// `set` と同じで、一緒に入れる値 `follow` も同じ1手でためる(`set_each_then`)。
    pub fn set_then(
        &mut self,
        src: &dyn Source,
        row: &RowId,
        col: &str,
        v: NewValue,
        follow: &Follow,
    ) -> Result<(), Skip> {
        self.gen += 1;
        let items = [(row.clone(), Some(v))];
        match self.set_each_then(src, col, &items, follow).pop() {
            Some(s) => Err(s),
            None => Ok(()),
        }
    }

    /// 複数の行に同じ値を1手でためる。直せない行は飛ばして返す(CE-10)。
    pub fn set_many(
        &mut self,
        src: &dyn Source,
        rows: &[RowId],
        col: &str,
        v: NewValue,
    ) -> Vec<Skip> {
        self.gen += 1;
        let items: Vec<(RowId, Option<NewValue>)> =
            rows.iter().map(|r| (r.clone(), Some(v.clone()))).collect();
        self.set_each(src, col, &items)
    }

    /// 行ごとに違う値を1手で当てる(CE-4 の一括の切り替え・CE-10)。Some(v) はためる(set と同じ決まり)、
    /// None はその行の `col` のためた値を外す(元に戻す。WB-17)。直せない行は飛ばして返す。重ねて渡した行は最初だけ。
    pub fn set_each(
        &mut self,
        src: &dyn Source,
        col: &str,
        items: &[(RowId, Option<NewValue>)],
    ) -> Vec<Skip> {
        self.gen += 1;
        self.set_each_then(src, col, items, &Follow::new())
    }

    /// `set_each` と同じで、`col` をある値にためた行には、`follow`(値の文字 → 一緒に入れる値)の値も同じ1手で
    /// ためる(cell-edit.then)。ためた値を別の値に直したか外したときは、前の値で一緒に入れた列のためた値を外す。
    /// 一緒に入れる列が直せないセルなら、その列だけ飛ばす(理由は返さない)。`if_empty` の値は、入れる先の列が
    /// 空(ためた値があればその値で見る)のときだけ入れ、外すのは一緒に入れた値と同じ値がたまっているときだけ
    /// (手で入れた値は外さない。cell-edit.then-if-empty)。
    pub fn set_each_then(
        &mut self,
        src: &dyn Source,
        col: &str,
        items: &[(RowId, Option<NewValue>)],
        follow: &Follow,
    ) -> Vec<Skip> {
        self.set_each_then_with(src, col, items, follow, &[])
    }

    /// `set_each_then` と同じで、`also`(行, 列, 値)のセルも同じ1手でためる(cell-edit.children-closed-by の閉じた
    /// 印・cell-edit.children-reopen で空にする印)。`col` を直せなかった行の `also` は入れない。`also` の直せない
    /// セルは飛ばす(理由は返さない。一緒に入れる値と同じ)。
    pub fn set_each_then_with(
        &mut self,
        src: &dyn Source,
        col: &str,
        items: &[(RowId, Option<NewValue>)],
        follow: &Follow,
        also: &[(RowId, String, NewValue)],
    ) -> Vec<Skip> {
        self.gen += 1;
        let mut bases = BTreeMap::new();
        let mut cells = Vec::new();
        let mut skips = Vec::new();
        let mut seen = BTreeSet::new();
        for (row, v) in items {
            if !seen.insert(row.clone()) {
                continue;
            }
            match self.plan(src, row, col, v.as_ref(), &mut bases) {
                Ok(Some(c)) => {
                    let of = |v: &Option<NewValue>| {
                        v.as_ref()
                            .and_then(follow_key)
                            .and_then(|k| follow.get(&k))
                            .map(Vec::as_slice)
                            .unwrap_or_default()
                    };
                    let (old, new) = (of(&c.before), of(&c.after));
                    cells.push(c);
                    for f in new.iter().filter(|f| f.col != col) {
                        if f.if_empty && !self.is_empty_now(src, row, &f.col) {
                            continue;
                        }
                        if let Ok(Some(c)) = self.plan(src, row, &f.col, Some(&f.value), &mut bases)
                        {
                            cells.push(c);
                        }
                    }
                    for f in old {
                        if f.col == col || new.iter().any(|n| n.col == f.col) {
                            continue;
                        }
                        // if_empty の値は、一緒に入れた値と同じ値がたまっているときだけ外す(手で入れた値は残す)。
                        if f.if_empty {
                            let put = crate::source::date_if_untyped(src, &f.col, f.value.clone());
                            if self.pending(row, &f.col) != Some(&put) {
                                continue;
                            }
                        }
                        if let Ok(Some(c)) = self.plan(src, row, &f.col, None, &mut bases) {
                            cells.push(c);
                        }
                    }
                }
                Ok(None) => {}
                Err(s) => skips.push(s),
            }
        }
        for (row, ac, av) in also {
            if ac == col
                || skips.iter().any(|s| s.row == *row)
                || cells.iter().any(|c| c.row == *row && c.col == *ac)
            {
                continue;
            }
            if let Ok(Some(c)) = self.plan(src, row, ac, Some(av), &mut bases) {
                cells.push(c);
            }
        }
        self.commit(cells, bases, true);
        skips
    }

    /// 行と列ごとに違う値を1手でためる(screen.vim-paste の行の値)。直せないセルは飛ばして返す。重ねて渡した
    /// (行, 列)は最初だけ。一緒に入れる値(`then`)は入れない(写した行の値をそのまま入れる)。
    pub fn set_cells(
        &mut self,
        src: &dyn Source,
        items: &[(RowId, String, NewValue)],
    ) -> Vec<Skip> {
        self.gen += 1;
        let mut bases = BTreeMap::new();
        let mut cells = Vec::new();
        let mut skips = Vec::new();
        let mut seen = BTreeSet::new();
        for (row, col, v) in items {
            if !seen.insert((row.clone(), col.clone())) {
                continue;
            }
            match self.plan(src, row, col, Some(v), &mut bases) {
                Ok(Some(c)) => cells.push(c),
                Ok(None) => {}
                Err(s) => skips.push(s),
            }
        }
        self.commit(cells, bases, true);
        skips
    }

    /// ためる変更の1手を取り消す。一番新しい手が保存の手なら何もせず false(`undo_save` を使う)。
    pub fn undo(&mut self) -> bool {
        self.gen += 1;
        if self.save_on_top(false) {
            return false;
        }
        let Some(mut step) = self.undo.pop() else {
            return false;
        };
        self.apply(&mut step, false);
        self.redo.push(step);
        true
    }

    /// ためる変更の1手をやり直す。次にやり直す手が保存の手なら何もせず false(`redo_save` を使う)。
    pub fn redo(&mut self) -> bool {
        self.gen += 1;
        if self.save_on_top(true) {
            return false;
        }
        let Some(mut step) = self.redo.pop() else {
            return false;
        };
        self.apply(&mut step, true);
        self.undo.push(step);
        true
    }

    /// 取り消せる手の数(画面が、ノートの作成・削除の手との前後を決めるのに使う)。
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// やり直せる手の数。
    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    /// 利用者の新しい手でやり直しの積みを消した回数。
    pub fn redo_epoch(&self) -> u64 {
        self.cleared
    }

    /// 新しい手(ノートの作成・削除)のあと: やり直しの積みを消す(ためる変更の新しい手と同じ)。
    pub fn clear_redo(&mut self) {
        self.gen += 1;
        self.redo.clear();
        self.cleared += 1;
    }

    /// 変えうる操作(ためる・取り消し・保存・捨てるなど)をするたびに増える数(stack.shared-pending)。
    /// 同じ数なら、ためた変更は前に見たときのまま。
    pub fn generation(&self) -> u64 {
        self.gen
    }

    pub fn pending(&self, row: &RowId, col: &str) -> Option<&NewValue> {
        self.cells.get(row).and_then(|m| m.get(col))
    }

    /// 未保存の数 = ためた (行, 列) の数。
    pub fn count(&self) -> usize {
        self.cells
            .values()
            .map(std::collections::BTreeMap::len)
            .sum()
    }

    pub fn rows(&self) -> Vec<RowId> {
        self.cells.keys().cloned().collect()
    }

    /// その行のためたセル(列の名前の順)。
    pub fn row_cells(&self, row: &RowId) -> Vec<(String, NewValue)> {
        self.cells
            .get(row)
            .map(|m| m.iter().map(|(c, v)| (c.clone(), v.clone())).collect())
            .unwrap_or_default()
    }

    /// 外で変わった行を受け取り、ためた変更のある行に「外で変更」の印を付ける(WB-16)。
    pub fn note_external(&mut self, rows: &[RowId]) {
        self.gen += 1;
        for row in rows {
            if let Some(st) = self.states.get_mut(row) {
                st.external = true;
            }
            // 今はためていないが、取り消し・やり直しで戻りうる行の記録にも印を付ける(印は付いている側に倒す)。
            for step in self.undo.iter_mut().chain(self.redo.iter_mut()) {
                for r in step.rows.iter_mut().filter(|r| &r.row == row) {
                    for st in [&mut r.before, &mut r.after] {
                        if st.base.is_some() {
                            st.external = true;
                        }
                    }
                }
            }
        }
    }

    /// 読み直した行のためたセルを、今の読んだ値と比べ、同じセルを1手として外す(WB-17)。
    /// 行のためる変更が無くなれば、その行の基準と印も外れる(undo で戻る)。外すものが無ければ手を積まない。
    /// `note_external` は読んだ値を見られないので、外の変化を受けたら続けてこれを呼ぶ。
    /// 外の変化で積む手なので、やり直しの積みは消さない(利用者の操作ではない)。
    pub fn drop_same(&mut self, src: &dyn Source, rows: &[RowId]) {
        self.gen += 1;
        let mut seen = BTreeSet::new();
        let mut cells = Vec::new();
        for row in rows {
            if !seen.insert(row.clone()) {
                continue;
            }
            for col in self.same_cols(src, row) {
                let before = self.pending(row, &col).cloned();
                let read = self.orig_of(row, &col);
                cells.push(CellChange {
                    row: row.clone(),
                    col,
                    before,
                    after: None,
                    read,
                });
            }
        }
        self.commit(cells, BTreeMap::new(), false);
    }

    pub fn external(&self, row: &RowId) -> bool {
        self.states.get(row).is_some_and(|s| s.external)
    }

    /// ためた変更のある行を、書く単位(`Source::unit`)ごとにまとめる(単位は最初に現れた順、行は昇順)。
    pub fn units(&self, src: &dyn Source) -> Vec<(RowId, Vec<RowId>)> {
        let mut out: Vec<(RowId, Vec<RowId>)> = Vec::new();
        for row in self.cells.keys() {
            let u = src.unit(row);
            match out.iter_mut().find(|(k, _)| *k == u) {
                Some((_, rows)) => rows.push(row.clone()),
                None => out.push((u, vec![row.clone()])),
            }
        }
        out
    }

    /// その書く単位の、ためた変更のある行。
    pub fn rows_in(&self, src: &dyn Source, unit: &RowId) -> Vec<RowId> {
        self.units(src)
            .into_iter()
            .find(|(u, _)| u == unit)
            .map(|(_, rows)| rows)
            .unwrap_or_default()
    }

    /// 書く単位のどれかの行に「外で変更」の印があるか(WB-16)。
    pub fn external_unit(&self, src: &dyn Source, unit: &RowId) -> bool {
        self.rows_in(src, unit).iter().any(|r| self.external(r))
    }

    /// 単位の中の行ごとの、書く直し(WB-17: 読んだ値と同じセルは除く。全部同じ行は除く)。
    fn unit_edits(&self, src: &dyn Source, rows: &[RowId]) -> Vec<(RowId, Vec<Edit>)> {
        rows.iter()
            .map(|r| (r.clone(), self.edits(src, r)))
            .filter(|(_, e)| !e.is_empty())
            .collect()
    }

    pub fn previews(&self, src: &dyn Source) -> Vec<Result<Preview, (RowId, EditError)>> {
        self.units(src)
            .into_iter()
            .filter_map(|(unit, rows)| {
                // WB-17: 読んだ値と同じセルは差分に出さない(全部同じ単位は書かないので出さない)。
                let edits = self.unit_edits(src, &rows);
                if edits.is_empty() {
                    return None;
                }
                let external = rows.iter().any(|r| self.external(r));
                Some(match src.preview_unit(&edits) {
                    Ok((before, after)) => Ok(Preview {
                        row: unit,
                        rows: edits.into_iter().map(|(r, _)| r).collect(),
                        before,
                        after,
                        external,
                    }),
                    Err(e) => Err((unit, e)),
                })
            })
            .collect()
    }

    /// 書く単位ごとに保存する。Saved の単位の変更は消え、基準は新しくなる。それ以外は残す(WB-14)。
    pub fn save(&mut self, src: &mut dyn Source) -> Vec<(RowId, Outcome)> {
        self.gen += 1;
        let rows = self.rows();
        self.save_rows(src, &rows)
    }

    /// 指定の行の書く単位だけを保存する(保存の確認の画面で1ファイルを選んで書くとき)。単位の中のためた変更は全部書く。
    /// 結果は単位ごと(形は save と同じ)。ためた変更の無い行と、重ねて渡した単位は飛ばす。
    pub fn save_rows(&mut self, src: &mut dyn Source, rows: &[RowId]) -> Vec<(RowId, Outcome)> {
        self.gen += 1;
        let units = self.units(src);
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        let mut written: Vec<Written> = Vec::new();
        for row in rows {
            if !self.cells.contains_key(row) && !units.iter().any(|(u, _)| u == row) {
                continue;
            }
            let unit = src.unit(row);
            if !seen.insert(unit.clone()) {
                continue;
            }
            let Some((_, unit_rows)) = units.iter().find(|(u, _)| *u == unit) else {
                continue;
            };
            // 基準(WB-4)は単位の中で1つ。違う基準の行が混ざれば、書かずに止める(基準の無いためる変更は作らないが、念のため)。
            let bases: BTreeSet<[u8; 32]> = unit_rows
                .iter()
                .filter_map(|r| self.states.get(r).and_then(|s| s.base))
                .map(|b| b.hash)
                .collect();
            let base = unit_rows
                .iter()
                .find_map(|r| self.states.get(r).and_then(|s| s.base));
            let (Some(base), 1) = (base, bases.len()) else {
                self.mark_external(unit_rows);
                out.push((unit, Outcome::Changed));
                continue;
            };
            // WB-17 の守り: 読んだ値と同じセルは書かない(クオートや書式だけが変わらないように)。
            // 全部が同じ行は書かずに、ためる変更から外す(外の変化と同じ扱いの手。結果には出さない)。
            let edits = self.unit_edits(src, unit_rows);
            let same: Vec<RowId> = unit_rows
                .iter()
                .filter(|r| !edits.iter().any(|(e, _)| e == *r))
                .cloned()
                .collect();
            self.drop_same(src, &same);
            if edits.is_empty() {
                continue;
            }
            // write-back.undo-save: 書く直前のバイト(基準と同じ中身のときだけ。違えば書かずに止まる)。
            let before = read_unit(src, &unit, &base.hash);
            match src.save_unit(&base, &edits) {
                Ok(next) => {
                    written.push(self.forget_written(src, &unit, &edits, before, &next));
                    out.push((unit, Outcome::Saved));
                }
                // write-back.merge-other-keys: ためたキーに外で触れていなければ、今の内容を基準にして書き直す。
                Err(SaveError::Changed) => match self.merge(src, unit_rows) {
                    Some(Ok((edits, before, next))) => {
                        written.push(self.forget_written(src, &unit, &edits, before, &next));
                        out.push((unit, Outcome::Merged));
                    }
                    None | Some(Err(SaveError::Changed)) => {
                        self.mark_external(unit_rows);
                        out.push((unit, Outcome::Changed));
                    }
                    Some(Err(e)) => out.push((unit, Outcome::Failed(e))),
                },
                Err(e) => out.push((unit, Outcome::Failed(e))),
            }
        }
        // write-back.undo-save: 書いた単位を、まとめて取り消しの1手にする(新しい手なので、やり直しの積みは消える)。
        if !written.is_empty() {
            self.undo.push(Step {
                saved: written,
                ..Step::default()
            });
            self.clear_redo();
        }
        out
    }

    /// 書いた行の変更を消し(積みの手には残す。保存の手を取り消すと、その前の手から戻せる)、保存の手の1単位を返す。
    fn forget_written(
        &mut self,
        src: &dyn Source,
        unit: &RowId,
        edits: &[(RowId, Vec<Edit>)],
        before: Option<Vec<u8>>,
        next: &Stamp,
    ) -> Written {
        let mut rows = Vec::new();
        for (r, _) in edits {
            let cells = self.cells.remove(r).unwrap_or_default();
            self.states.remove(r);
            let orig = cells
                .keys()
                .filter_map(|c| {
                    self.orig
                        .remove(&(r.clone(), c.clone()))
                        .map(|v| (c.clone(), v))
                })
                .collect();
            self.orig.retain(|(row, _), _| row != r);
            rows.push(Kept {
                row: r.clone(),
                cells,
                orig,
            });
        }
        Written {
            unit: unit.clone(),
            rows,
            before,
            after: read_unit(src, unit, &next.hash),
        }
    }

    /// 書いた行を、積みの全部の手から除く(保存の手を取り消せなくなったとき。前の手はもう当てられない)。
    fn drop_rows_everywhere(&mut self, rows: &[RowId]) {
        for r in rows {
            for s in self.undo.iter_mut().chain(self.redo.iter_mut()) {
                s.drop_row(r);
            }
        }
        self.undo.retain(|s| !s.is_empty());
        self.redo.retain(|s| !s.is_empty());
    }

    /// 一番新しい手(`redo` なら次にやり直す手)が保存の手か(write-back.undo-save-order)。
    pub fn save_on_top(&self, redo: bool) -> bool {
        let stack = if redo { &self.redo } else { &self.undo };
        stack.last().is_some_and(|s| !s.saved.is_empty())
    }

    /// write-back.undo-save: 一番新しい保存の手を取り消す。書いた単位を全部、書く直前のバイトに戻し、書いた変更を
    /// ためる変更に戻す(write-back.undo-save-pending)。どれかの単位が書いたあとに変わっていれば、どれも書かずに
    /// 断り、手を外す(write-back.undo-save-external)。保存の手でなければ None。
    pub fn undo_save(&mut self, src: &mut dyn Source) -> Option<SaveUndo> {
        self.gen += 1;
        if !self.save_on_top(false) {
            return None;
        }
        let step = self.undo.pop()?;
        Some(self.swap_save(src, step, false))
    }

    /// write-back.redo-save: 取り消した保存の手をやり直す。書いた単位を全部、保存したときのバイトに書き直し、
    /// その変更をためる変更から外す。保存の手でなければ None。
    pub fn redo_save(&mut self, src: &mut dyn Source) -> Option<SaveUndo> {
        self.gen += 1;
        if !self.save_on_top(true) {
            return None;
        }
        let step = self.redo.pop()?;
        Some(self.swap_save(src, step, true))
    }

    /// 保存の手を当てる(`forward` = やり直し: before → after。取り消し: after → before)。
    fn swap_save(&mut self, src: &mut dyn Source, step: Step, forward: bool) -> SaveUndo {
        let rows: Vec<RowId> = step
            .saved
            .iter()
            .flat_map(|w| w.rows.iter().map(|k| k.row.clone()))
            .collect();
        let pick = |w| pick_bytes(w, forward);
        // 外で変わった単位(と、戻す元が分からない単位)。今のディスクが、最後に書いた内容のときだけ書く。
        let changed: Vec<RowId> = step
            .saved
            .iter()
            .filter(|w| match pick(w) {
                Some((from, _)) => read_unit(src, &w.unit, &content_hash(from)).is_none(),
                None => true,
            })
            .map(|w| w.unit.clone())
            .collect();
        // 書いた行のためる変更が、思っている形でなければ(ふつうは無い)、上書きしないよう断る。取り消しでは
        // ためる変更が無いはずで、やり直しでは取り消したときに戻したままのはず。
        let busy = step.saved.iter().flat_map(|w| &w.rows).any(|k| {
            let now = self.cells.get(&k.row);
            if forward {
                now != Some(&k.cells) && !(k.cells.is_empty() && now.is_none())
            } else {
                now.is_some()
            }
        });
        if !changed.is_empty() || busy {
            // やり直しで断ったときは、取り消したあとのためる変更をそのまま残す(やり直しの手だけ外す)。
            if !forward {
                self.drop_rows_everywhere(&rows);
            }
            let changed = if changed.is_empty() {
                step.saved.iter().map(|w| w.unit.clone()).collect()
            } else {
                changed
            };
            return SaveUndo::Changed(changed);
        }
        let mut done: Vec<(&Written, Stamp)> = Vec::new();
        for w in &step.saved {
            let Some((from, to)) = pick(w) else { continue };
            match src.replace_unit(&w.unit, &content_hash(from), to) {
                Ok(st) => done.push((w, st)),
                Err(e) => {
                    // 書いた単位を元に戻す。戻せなければ手を外す(どこまで書いたかが分からない)。
                    let mut back = true;
                    for (d, _) in done.iter().rev() {
                        if let Some((from, to)) = pick(d) {
                            back &= src.replace_unit(&d.unit, &content_hash(to), from).is_ok();
                        }
                    }
                    if back {
                        if forward {
                            self.redo.push(step.clone());
                        } else {
                            self.undo.push(step.clone());
                        }
                    } else if !forward {
                        self.drop_rows_everywhere(&rows);
                    }
                    return SaveUndo::Failed(w.unit.clone(), e);
                }
            }
        }
        for (w, st) in &done {
            for k in &w.rows {
                if forward {
                    self.cells.remove(&k.row);
                    self.states.remove(&k.row);
                    self.orig.retain(|(row, _), _| row != &k.row);
                } else {
                    if !k.cells.is_empty() {
                        self.cells.insert(k.row.clone(), k.cells.clone());
                        let base = src.stamp(&k.row).unwrap_or(*st);
                        self.states.insert(
                            k.row.clone(),
                            RowState {
                                base: Some(base),
                                external: false,
                            },
                        );
                    }
                    for (c, v) in &k.orig {
                        self.orig.insert((k.row.clone(), c.clone()), v.clone());
                    }
                }
            }
            self.restamp(&w.rows, st);
        }
        let units = done.iter().map(|(w, _)| w.unit.clone()).collect();
        if forward {
            self.undo.push(step);
        } else {
            self.redo.push(step);
        }
        SaveUndo::Done(units, rows)
    }

    /// 書いたあと、積みの手の記録の基準のうち、書いた中身と同じハッシュのものを新しい基準にする
    /// (同じ中身を書き直すと更新時刻だけが変わり、外の変更と誤らないように。write-back.new-baseline-after-write)。
    fn restamp(&mut self, rows: &[Kept], st: &Stamp) {
        let fix = |b: &mut Option<Stamp>| {
            if b.is_some_and(|b| b.hash == st.hash) {
                *b = Some(*st);
            }
        };
        for k in rows {
            if let Some(s) = self.states.get_mut(&k.row) {
                fix(&mut s.base);
            }
            for step in self.undo.iter_mut().chain(self.redo.iter_mut()) {
                for r in step.rows.iter_mut().filter(|r| r.row == k.row) {
                    fix(&mut r.before.base);
                    fix(&mut r.after.base);
                }
            }
        }
    }

    /// write-back.merge-other-keys: 外で変わった書く単位を読み直し、どの行もまだあり、ためたどのセルも今の値が直し始めたときの
    /// 値と同じ(外の変更が別のキーだけ)なら、今の内容を基準にして書く。書いたら Some(Ok(書いた直し))。合わせられなければ None
    /// (基準と印は呼ぶ側が止まったときと同じに扱う)。読み直したあとに書く前にまた変われば Some(Err(Changed))。
    fn merge(&mut self, src: &mut dyn Source, rows: &[RowId]) -> Option<Result<Merged, SaveError>> {
        let cols: Vec<(RowId, String)> = rows
            .iter()
            .flat_map(|r| {
                self.cells
                    .get(r)
                    .into_iter()
                    .flat_map(move |m| m.keys().map(move |c| (r.clone(), c.clone())))
            })
            .collect();
        // 直し始めたときの値を覚えていないセルがあれば合わせない(取り消しで戻ったセルなど)。
        if cols.iter().any(|k| !self.orig.contains_key(k)) {
            return None;
        }
        src.reload(rows.first()?).ok()?;
        if rows.iter().any(|r| src.stamp(r).is_none()) {
            return None;
        }
        if cols
            .iter()
            .any(|(r, c)| self.orig.get(&(r.clone(), c.clone())) != Some(&src.get(r, c).value))
        {
            return None;
        }
        let stamp = src.stamp(&rows[0])?;
        for r in rows {
            if let Some(st) = self.states.get_mut(r) {
                st.base = Some(stamp);
                st.external = false;
            }
        }
        let edits = self.unit_edits(src, rows);
        let before = read_unit(src, &src.unit(&rows[0]), &stamp.hash);
        Some(
            src.save_unit(&stamp, &edits)
                .map(|next| (edits, before, next)),
        )
    }

    /// 読み込み口が自分で書いた(ためた値に触れない書き込み。SC-17 の行を足す)あと、`old` を基準にしていた行の基準を
    /// `new` に進める。外で変わった印のある行は進めない(WB-16)。
    pub fn rebase(&mut self, old: &Stamp, new: &Stamp) {
        self.gen += 1;
        for st in self.states.values_mut() {
            if !st.external && st.base.is_some_and(|b| b.hash == old.hash) {
                st.base = Some(*new);
            }
        }
    }

    fn mark_external(&mut self, rows: &[RowId]) {
        for r in rows {
            if let Some(st) = self.states.get_mut(r) {
                st.external = true;
            }
        }
    }

    /// WB-16 の「外の変更の上に書く」: 今のファイルを読み直して基準にし、印を消す。
    pub fn overwrite(&mut self, src: &mut dyn Source, row: &RowId) -> std::io::Result<()> {
        self.gen += 1;
        self.overwrite_if(src, row, None).map(|_| ())
    }

    /// 画面からの「外の変更の上に書く」: 読み直した内容のハッシュが `seen`(利用者に見せた差分の元の内容)と同じときだけ
    /// 基準を進めて印を消し、Ok(true)。違えば基準も印も変えず Ok(false)(見せていない内容の上に書かない。WB-9・WB-16)。
    pub fn overwrite_seen(
        &mut self,
        src: &mut dyn Source,
        row: &RowId,
        seen: [u8; 32],
    ) -> std::io::Result<bool> {
        self.gen += 1;
        self.overwrite_if(src, row, Some(seen))
    }

    /// 読み直し、(seen があれば一致するときだけ)今の内容を基準にして印を消す。基準を進めたら true。
    fn overwrite_if(
        &mut self,
        src: &mut dyn Source,
        row: &RowId,
        seen: Option<[u8; 32]>,
    ) -> std::io::Result<bool> {
        let had = self.cells.contains_key(row);
        src.reload(row)?;
        // WB-17: 読み直した値と同じになったセルは書かない。
        self.drop_same(src, std::slice::from_ref(row));
        if !had {
            return Ok(false);
        }
        let stamp = src.stamp(row).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, Msg::NoBaseAfterReload.text())
        })?;
        if seen.is_some_and(|h| h != stamp.hash) {
            return Ok(false);
        }
        if !self.cells.contains_key(row) {
            // 全部が読み直した値と同じで外れた。書くものは無く、基準と印も外れている。
            return Ok(true);
        }
        self.states.insert(
            row.clone(),
            RowState {
                base: Some(stamp),
                external: false,
            },
        );
        Ok(true)
    }

    /// WB-16 の「ためた変更を捨てる」。その行の変更を1手として消す。
    pub fn discard(&mut self, row: &RowId) {
        self.gen += 1;
        self.discard_rows(std::slice::from_ref(row));
    }

    /// 複数の行(1つの書く単位など)の変更を1手として消す。
    pub fn discard_rows(&mut self, rows: &[RowId]) {
        self.gen += 1;
        let me = &*self;
        let cells = rows
            .iter()
            .filter_map(|row| me.cells.get(row).map(|m| (row, m)))
            .flat_map(|(row, m)| {
                m.iter().map(move |(col, v)| CellChange {
                    row: row.clone(),
                    col: col.clone(),
                    before: Some(v.clone()),
                    after: None,
                    read: me.orig_of(row, col),
                })
            })
            .collect();
        self.commit(cells, BTreeMap::new(), true);
    }

    // ---- 内側 ----

    /// その行のためたセルのうち、今の読んだ値と同じ列(WB-17)。
    fn same_cols(&self, src: &dyn Source, row: &RowId) -> Vec<String> {
        self.cells
            .get(row)
            .map(|m| {
                m.iter()
                    .filter(|(col, v)| same_as_read(v, &src.get(row, col).value))
                    .map(|(col, _)| col.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 1つのセルの変更を決める。何もしないなら Ok(None)。基準が要る行は bases に取る。
    /// v が None なら、ためた値を外す(読むだけかを見ない。読むだけのセルにためた値は無い)。
    /// 行 `row` の列 `col` の今の値(ためた値があればその値)が空か(cell-edit.then-if-empty)。
    fn is_empty_now(&self, src: &dyn Source, row: &RowId, col: &str) -> bool {
        match self.pending(row, col) {
            Some(v) => new_value_empty(v),
            None => src
                .get(row, col)
                .value
                .as_ref()
                .is_none_or(crate::types::is_empty),
        }
    }

    fn plan(
        &self,
        src: &dyn Source,
        row: &RowId,
        col: &str,
        v: Option<&NewValue>,
        bases: &mut BTreeMap<RowId, Stamp>,
    ) -> Result<Option<CellChange>, Skip> {
        let before = self.pending(row, col).cloned();
        let after = match v {
            None => None,
            Some(v) => {
                let cell = src.get(row, col);
                if let Some(reason) = cell.lock {
                    return Err(Skip {
                        row: row.clone(),
                        reason,
                    });
                }
                // CE-16・CE-18: リストのセル(値がリストか、列の型がリスト)に、リストでない値(空にする Null は除く)は当てない。
                // 当てると `tags: foo` のように書き方が変わる(書き戻しでも NotEditable)。
                let list_cell = matches!(cell.value, Some(Value::List(_)))
                    || src.kind(col).kind == crate::types::Kind::List;
                // CE-29: キーの名前の変更・削除は値の書き方を変えないので、リストのセルにも当てる。
                if list_cell
                    && !matches!(
                        v,
                        NewValue::List(_)
                            | NewValue::Null
                            | NewValue::RenameKey(_)
                            | NewValue::DeleteKey
                    )
                {
                    return Err(Skip {
                        row: row.clone(),
                        reason: Msg::SkipListCell.text().to_string(),
                    });
                }
                // SR-18: キーの無いセルを空にしてもキーを足さない(ためた値があれば、それを消すだけ)。
                // WB-17: 最後に読んだ値と同じ値は、ためない(ためていればそれを外す)。
                // WB-18: 型の決まらない列の日付・日時の形だけの文字は、日付として(囲まずに)書く。
                let v = crate::source::date_if_untyped(src, col, v.clone());
                if same_as_read(&v, &cell.value) {
                    None
                } else {
                    Some(v)
                }
            }
        };
        if before == after {
            return Ok(None);
        }
        if after.is_some() && !self.cells.contains_key(row) && !bases.contains_key(row) {
            let stamp = src.stamp(row).ok_or_else(|| Skip {
                row: row.clone(),
                reason: Msg::SkipNotLoaded.text().to_string(),
            })?;
            bases.insert(row.clone(), stamp);
        }
        // 新しくためるセルは今の読んだ値を、ためていたセルは直し始めたときの値を引き継ぐ。
        let read = if before.is_none() {
            Some(src.get(row, col).value)
        } else {
            self.orig_of(row, col)
        };
        Ok(Some(CellChange {
            row: row.clone(),
            col: col.to_string(),
            before,
            after,
            read,
        }))
    }

    /// そのセルを直し始めたときに読んでいた値(write-back.merge-other-keys)。覚えていなければ None。
    fn orig_of(&self, row: &RowId, col: &str) -> Option<Option<Value>> {
        self.orig.get(&(row.clone(), col.to_string())).cloned()
    }

    /// セルの変更を当て、行の状態を合わせ、1手として積む。`clear_redo` が偽なのは外の変化で積む手(drop_same)。
    fn commit(&mut self, cells: Vec<CellChange>, bases: BTreeMap<RowId, Stamp>, clear_redo: bool) {
        if cells.is_empty() {
            return;
        }
        let touched: BTreeSet<RowId> = cells.iter().map(|c| c.row.clone()).collect();
        let befores: Vec<(RowId, RowState)> = touched
            .iter()
            .map(|r| (r.clone(), self.states.get(r).copied().unwrap_or(EMPTY)))
            .collect();
        for c in &cells {
            self.put_cell(c, c.after.clone());
        }
        let mut rows = Vec::new();
        for (row, before) in befores {
            let after = if self.cells.contains_key(&row) {
                RowState {
                    base: before.base.or_else(|| bases.get(&row).copied()),
                    external: before.external,
                }
            } else {
                EMPTY
            };
            self.put_state(&row, after);
            rows.push(RowChange { row, before, after });
        }
        self.undo.push(Step {
            cells,
            rows,
            saved: Vec::new(),
        });
        if clear_redo {
            self.clear_redo();
        }
    }

    /// 1手を当てる(forward = やり直し)。行の状態を手の記録から戻すのは「ためた変更なし → あり」の行だけ。
    /// 前後どちらでもためた変更がある行は、今の状態(note_external・save の印、overwrite の基準)を保つ。
    /// 「あり → なし」の行は、今の状態を手の記録に書き戻してから空にする(戻したときに新しいほうが使われる)。
    fn apply(&mut self, step: &mut Step, forward: bool) {
        let had: Vec<bool> = step
            .rows
            .iter()
            .map(|r| self.cells.contains_key(&r.row))
            .collect();
        for c in &step.cells {
            let v = if forward { &c.after } else { &c.before };
            self.put_cell(c, v.clone());
        }
        for (r, had) in step.rows.iter_mut().zip(had) {
            let has = self.cells.contains_key(&r.row);
            let current = self.states.get(&r.row).copied().unwrap_or(EMPTY);
            let (target, other) = if forward {
                (&mut r.after, &mut r.before)
            } else {
                (&mut r.before, &mut r.after)
            };
            match (had, has) {
                (true, true) => {}
                (true, false) => {
                    *other = current;
                    self.put_state(&r.row, EMPTY);
                }
                (false, true) => {
                    let st = *target;
                    self.put_state(&r.row, st);
                }
                (false, false) => self.put_state(&r.row, EMPTY),
            }
        }
    }

    /// セルにためた値を当て、直し始めたときの値を合わせる: ためた変更が新しくできたら `c.read` を覚え、無くなれば忘れる。
    fn put_cell(&mut self, c: &CellChange, v: Option<NewValue>) {
        let had = self.pending(&c.row, &c.col).is_some();
        let has = v.is_some();
        self.put(&c.row, &c.col, v);
        let k = (c.row.clone(), c.col.clone());
        match (had, has, &c.read) {
            (false, true, Some(r)) => {
                self.orig.insert(k, r.clone());
            }
            (false, true, None) | (_, false, _) => {
                self.orig.remove(&k);
            }
            (true, true, _) => {}
        }
    }

    fn put(&mut self, row: &RowId, col: &str, v: Option<NewValue>) {
        match v {
            Some(v) => {
                self.cells
                    .entry(row.clone())
                    .or_default()
                    .insert(col.to_string(), v);
            }
            None => {
                if let Some(m) = self.cells.get_mut(row) {
                    m.remove(col);
                    if m.is_empty() {
                        self.cells.remove(row);
                    }
                }
            }
        }
    }

    fn put_state(&mut self, row: &RowId, st: RowState) {
        if st == EMPTY {
            self.states.remove(row);
        } else {
            self.states.insert(row.clone(), st);
        }
    }

    /// 書く変更。読んだ値と同じセルは除く(WB-17。undo で戻ったセルなどを書いて書式だけが変わらないように)。
    fn edits(&self, src: &dyn Source, row: &RowId) -> Vec<Edit> {
        self.cells
            .get(row)
            .map(|m| {
                m.iter()
                    .filter(|(k, v)| !same_as_read(v, &src.get(row, k).value))
                    .map(|(k, v)| Edit {
                        key: k.clone(),
                        value: v.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// 保存の手の単位の (今あるはずのバイト, 書くバイト)。`forward` = やり直し。どちらかが分からなければ None。
fn pick_bytes(w: &Written, forward: bool) -> Option<(&Vec<u8>, &Vec<u8>)> {
    let (from, to) = if forward {
        (&w.before, &w.after)
    } else {
        (&w.after, &w.before)
    };
    from.as_ref().zip(to.as_ref())
}

/// 書く単位の今のディスクのバイト。中身のハッシュが `hash` のときだけ(違えば・読めなければ None)。
fn read_unit(src: &dyn Source, unit: &RowId, hash: &[u8; 32]) -> Option<Vec<u8>> {
    src.unit_bytes(unit)
        .ok()
        .filter(|b| &content_hash(b) == hash)
}

/// ためる値と読んだ値が同じか(WB-17)。型を見て比べる: Null と Null、Str・Date と Str は完全一致、
/// Int・Float は数として同じ、Bool と Bool。それ以外(数と文字、Null と空の文字列など)は違う。
/// List は要素の文字列の並びで比べ、空の並びは Null と同じ(書くと `key:` になる。CE-19)。
fn same_value(new: &NewValue, old: &Value) -> bool {
    match (new, old) {
        (NewValue::Null, Value::Null) => true,
        (NewValue::List(a), Value::Null) => a.is_empty(),
        // `key: ""` に空の並び: 外す要素が無いので書かない(書くと `key:` に変わる)。
        (NewValue::List(a), Value::Str(s)) if s.is_empty() => a.is_empty(),
        (NewValue::List(a), Value::List(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(x, y)| matches!(y, Value::Str(y) if x == y))
        }
        // WB-18: 日付は読んだ文字列と比べる(素の日付も Str で読まれる)。
        (NewValue::Str(a) | NewValue::Date(a), Value::Str(b)) => a == b,
        (NewValue::Bool(a), Value::Bool(b)) => a == b,
        (NewValue::Int(a), Value::Int(b)) => a == b,
        (NewValue::Float(a), Value::Float(b)) => a == b,
        (NewValue::Int(a), Value::Float(b)) | (NewValue::Float(b), Value::Int(a)) => {
            int_eq_float(*a, *b)
        }
        _ => false,
    }
}

/// 整数と小数が数として同じか。f64 に丸めて比べると 2^53 を超える整数で誤るので、
/// 小数が有限・整数値・i64 の範囲の中のときだけ i64 にして比べる。
fn int_eq_float(a: i64, b: f64) -> bool {
    // i64::MIN は -2^63 でちょうど表せる。上は 2^63 未満(2^63 は i64 に入らない)。
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    b.is_finite() && b.fract() == 0.0 && (-LIMIT..LIMIT).contains(&b) && b as i64 == a
}

/// ためる値が、読んだセル(None = キーが無い)と同じか。キーの無いセルに Null は同じとみる(SR-18)。
fn same_as_read(v: &NewValue, read: &Option<Value>) -> bool {
    match read {
        // 空の並びも、キーの無いセルには何も書かない。
        None => matches!(v, NewValue::Null) || matches!(v, NewValue::List(a) if a.is_empty()),
        Some(old) => same_value(v, old),
    }
}

#[cfg(test)]
#[path = "test_changes_unit.rs"]
mod tests;
