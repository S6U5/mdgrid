//! 表の行と列の組み立て(`impl App` の続き)。`.base` があれば `Base::build`、無ければ `default_grid`(BV-1・BV-4・BV-5)。
//! その上にビューの設定(NV-20。`settings::apply`)を重ね、
//! ためた値を重ねて計算し直し、簡易の絞り込み(NV-2)・同じ値の絞り込み(NV-8)・一時的な並べ替え(NV-3)を
//! 重ねる(`overlay`)。値を直した行は、保存か移動の操作まで元の位置に留める(NV-12)。
//! 列の順は表の側が持ち、新しい列は右に足す。ビューの切り替えの後の組み直し(BV-13。タブと切り替えは
//! native_views.rs)、グループの見出しの開閉(SR-2)、
//! 列の幅の変更(SR-3・NV-4 の `<` `>` とドラッグ)もここ。列を隠す・戻す・動かす・固定する(NV-4)は columns.rs。
//! 核には Source・Changes・Base・default_grid・expr::Val だけで触れる(SC-14)。

use super::app::App;
use mdgrid::base::{self, Base, Grid, Shown};
use mdgrid::display::Item;
use mdgrid::expr::{to_val, Val};
use mdgrid::i18n::Msg;
use mdgrid::print::{self, val_value};
use mdgrid::rules::{self, Reason};
use mdgrid::settings::{self, Group};
use mdgrid::source::{NewValue, RowId, Value};
use mdgrid::summary::{self, Summary};
use mdgrid::types::Kind;
use std::collections::{HashMap, HashSet};

/// 開いた `.base`(BV-13)。
pub(crate) struct BaseFile {
    pub base: Base,
    /// ヘッダーに出す名前(`.base` のファイル名。SR-1)。
    pub name: String,
    /// 選んだビューの添字。
    pub view: usize,
}

/// 表の1行: グループの見出し(`App.groups` の添字)か、ノートの行(`App.rows` の添字)か、
/// 行として数えず選べない行(`Gap`)。選べない行は、2つ目からの見出しの上の空き(SR-30)か、別のまとまりにある親を
/// 添えた薄い行(navigation.parent-child-away-mark。どの親かは `App.ghost_slots` に持つ)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slot {
    Head(usize),
    Row(usize),
    Gap,
}

/// navigation.parent-child-away-mark: 子のまとまりに添える、別のまとまりにある親(か祖先)の薄い行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ghost {
    /// 親のノートの行。
    pub row: RowId,
    /// そのまとまりの中の深さ(一番上の段は 0)。
    pub depth: usize,
    /// そのまとまりの中で、その下に並ぶ直の子の数(navigation.parent-child-count)。
    pub kids: usize,
    /// NV-28: そのまとまりの中の WBS の番号と、そのまとまりの子孫の進み具合(WBS を出さなければ None)。
    pub num: Option<String>,
    pub pct: Option<u8>,
}

/// 組み立て直しの前後で同じ行を探す鍵(BV-10)。
#[derive(PartialEq, Eq)]
pub(crate) enum SlotKey {
    Head(String),
    Row(RowId),
}

/// `Drag::col` で、表の列でなくノートの欄(名前の欄)を指す値(表の列の添字と重ならない)。
pub(crate) const NOTE_COL: usize = usize::MAX;

/// 列のドラッグ(SR-3): 動かしている列(ノートの欄は `NOTE_COL`)と、その列の左端の桁。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Drag {
    pub col: usize,
    pub x0: usize,
}

/// ためた値をフロントマターの値の形にする(NV-12)。
pub(crate) fn value_of(nv: &NewValue) -> Value {
    match nv {
        NewValue::Null => Value::Null,
        NewValue::Str(s) | NewValue::Date(s) => Value::Str(s.clone()),
        NewValue::Bool(b) => Value::Bool(*b),
        NewValue::Int(i) => Value::Int(*i),
        NewValue::Float(f) => Value::Float(*f),
        NewValue::List(items) => Value::List(items.iter().map(|s| Value::Str(s.clone())).collect()),
        // CE-29: 名前を変える・消すキーは、保存まで印の文字として並べ・絞り込む。
        NewValue::RenameKey(to) => Value::Str(format!("→ {to}")),
        NewValue::DeleteKey => Value::Null,
    }
}

impl App {
    /// ノートのキーの値に、ためた値を重ねたもの(NV-12)。
    pub(crate) fn prop(&self, row: &RowId, key: &str) -> Option<Value> {
        match self.changes.pending(row, key) {
            Some(nv) => Some(value_of(nv)),
            None => self.src.get(row, key).value,
        }
    }

    /// ビューの設定(NV-14・NV-19)で比べる値: ノートのキーはためた値を重ねた値、計算の列(`file.*`・
    /// `formula.*`)は画面の値(`Shown::Computed`)を `Value` に写したもの。評価できない式は値なし。
    pub(crate) fn setting_value(&self, row: &RowId, col: &str) -> Option<Value> {
        match self.cell(row, col) {
            Shown::Computed(v) => Some(val_value(&v)),
            Shown::Unsupported(_) => None,
            Shown::Prop(_) => self.prop(row, col),
        }
    }

    /// 重ね順の2段目(NV-20): `.base` の結果に、ビューの設定を重ねる(絞る・並べる・まとめる)。
    /// まとまりの列に値の候補があれば、まとまりは候補の順(navigation.group-values-order)。
    fn apply_settings(
        &self,
        rows: Vec<RowId>,
        groups: Vec<(String, std::ops::Range<usize>)>,
    ) -> (Vec<RowId>, Vec<(String, std::ops::Range<usize>)>) {
        let (rows, groups) = self.order_base_groups(rows, groups);
        if self.settings.no_conditions() {
            return (rows, groups);
        }
        let get = |r: &RowId, c: &str| self.setting_value(r, c);
        let kind = |c: &str| self.column_kind(c);
        let values = |c: &str| self.rule_values(c);
        settings::apply_with(rows, groups, &self.settings, &get, &kind, &values)
    }

    /// 列 `col` の値の候補(`[rules.<列>] values`。重ねたもの)。
    fn rule_values(&self, col: &str) -> Option<Vec<String>> {
        self.prof.resolved.rules.get(col)?.values.clone()
    }

    /// navigation.group-values-order: `.base` の groupBy のまとまりのまま(ビューの設定でまとめ直さない)なら、
    /// groupBy の列の値の候補の順に並べ直す。
    fn order_base_groups(
        &self,
        rows: Vec<RowId>,
        groups: Vec<(String, std::ops::Range<usize>)>,
    ) -> (Vec<RowId>, Vec<(String, std::ops::Range<usize>)>) {
        if groups.is_empty() || self.settings.group != Group::Inherit {
            return (rows, groups);
        }
        let Some((col, dir)) = self.base_group_by() else {
            return (rows, groups);
        };
        let Some(values) = self.rule_values(&col) else {
            return (rows, groups);
        };
        let dir = match dir {
            base::Dir::Asc => settings::Dir::Asc,
            base::Dir::Desc => settings::Dir::Desc,
        };
        // 値の無い行のまとまりは、見出しの文字が候補と同じでも候補に数えない。
        settings::order_groups_by(rows, groups, &values, dir, &|row| {
            self.setting_value(row, &col)
        })
    }

    /// `.base` の今のビューの groupBy の列と向き(mdgrid のビューは groupBy を持たない)。
    fn base_group_by(&self) -> Option<(String, base::Dir)> {
        if self.nv.at.is_some() {
            return None;
        }
        let b = self.base.as_ref()?;
        b.base.views.get(b.view)?.group_by.clone()
    }

    /// 今のまとまりの列(ビューの設定でまとめ直した列か、`.base` の groupBy の列)。まとめていなければ None。
    pub(crate) fn group_col(&self) -> Option<String> {
        match &self.settings.group {
            Group::Off => None,
            Group::By { col, .. } => Some(col.clone()),
            Group::Inherit => self.base_group_by().map(|(c, _)| c),
        }
    }

    /// navigation.group-values-icon: まとまり `g` の見出しに出す「字 名前」(`[rules.<列>] icons`・`labels`)。
    /// 書いていない値と、値の無い行のまとまりは None(見出しは値のまま)。
    pub(crate) fn group_shown(&self, g: usize) -> Option<String> {
        let (h, range) = self.groups.get(g)?;
        let col = self.group_col()?;
        let first = self.rows.get(range.start)?;
        if settings::value_keys(self.setting_value(first, &col).as_ref()) == [None] {
            return None;
        }
        self.prof.resolved.value_shown(&col, h)
    }

    pub(crate) fn build_grid(&self) -> Result<Grid, String> {
        // CE-28: 足した列は、まだ無ければ右に足す(ノートに値が入れば、どの組み立てでも普通の列になる)。
        self.build_view_grid().map(|mut g| {
            for c in &self.built.extra_cols {
                if !g.columns.iter().any(|x| &x.id == c) {
                    g.columns.push(base::Column {
                        id: c.clone(),
                        title: c.clone(),
                    });
                }
            }
            g
        })
    }

    fn build_view_grid(&self) -> Result<Grid, String> {
        // BV-17: mdgrid のビューを選んでいれば、その定義で組む(native_views.rs)。
        if let Some(g) = self.native_grid() {
            return g;
        }
        let Some(b) = &self.base else {
            // base-view.table-sort: ビューの無い表は表の既定の並べ替えで並べる。
            let prop = |r: &RowId, k: &str| self.prop(r, k);
            return Ok(base::default_grid_sorted(
                self.src.as_ref(),
                &prop,
                &self.table_sort.rules,
                self.today,
                self.now,
            ));
        };
        if b.base.views.is_empty() {
            return Err(Msg::PrintNoViews.text().into());
        }
        let prop = |r: &RowId, k: &str| self.prop(r, k);
        b.base
            .build(b.view, self.src.as_ref(), &prop, self.today, self.now)
    }

    /// screen.rich-cells-table-wide: 表の全部の行(`.base` があればその全体の絞り込みを通った行、無ければ読んだ行の
    /// 全部)。ビューの絞り込みと簡易の絞り込みの前の行で、札にするかを決めるのに使う。
    pub(crate) fn table_rows(&self) -> Vec<RowId> {
        match &self.base {
            Some(b) => {
                let prop = |r: &RowId, k: &str| self.prop(r, k);
                b.base
                    .table_rows(self.src.as_ref(), &prop, self.today, self.now)
            }
            None => self.src.rows(),
        }
    }

    /// cell-view.lookup-shown: 式の列の値を引いたほかのノートのキー(値の名前で見せる)。無ければ None。
    pub(crate) fn lookup_key(&self, col: &str) -> Option<String> {
        if let Some(b) = self.native_synth() {
            return b.lookup_key(col);
        }
        self.base.as_ref()?.base.lookup_key(col)
    }

    /// セル1つの見せ方の元(BV-7)。`.base` なしならノートのキーのセル。
    pub(crate) fn cell(&self, row: &RowId, col: &str) -> Shown {
        if let Some(b) = self.native_synth() {
            let prop = |r: &RowId, k: &str| self.prop(r, k);
            return b.cell(self.src.as_ref(), &prop, row, col, self.today, self.now);
        }
        match &self.base {
            Some(b) => {
                let prop = |r: &RowId, k: &str| self.prop(r, k);
                b.base
                    .cell(self.src.as_ref(), &prop, row, col, self.today, self.now)
            }
            None => Shown::Prop(self.src.get(row, col)),
        }
    }

    /// 列の型(CV-4・CV-2・NV-19)。組み立て直しのたびに `.base` の結果の行の全部から一度だけ決めた型
    /// (`col_kinds`)を引く。表の寄せとビューの設定の絞り込み・並べ替え・グループは同じ型を使う。
    /// 決めていない列(ビューに無いノートのキー)はその場で決める。
    pub(crate) fn column_kind(&self, col: &str) -> Kind {
        // CE-35: 設定の `[types]` で決めた型が先(ノートのキーの列だけ)。
        if !col.starts_with("file.") && !col.starts_with("formula.") {
            if let Some(k) = self.prof.resolved.types.get(col) {
                return *k;
            }
        }
        self.guessed_kind(col)
    }

    /// CE-35: 列の型(設定の `[types]` が先、無ければノートの型)。表に出ていない列(新しいノートの欄など)にも使う。
    pub(crate) fn col_type(&self, col: &str) -> Kind {
        if !col.starts_with("file.") && !col.starts_with("formula.") {
            if let Some(k) = self.prof.resolved.types.get(col) {
                return *k;
            }
        }
        self.src.kind(col).kind
    }

    /// 設定の `[types]` を見ない列の型(ルートフォルダの型の設定か推定。CE-2。型の窓の「自動」に添える)。
    pub(crate) fn guessed_kind(&self, col: &str) -> Kind {
        match self.built.col_kinds.get(col) {
            Some(k) => *k,
            None => self.kind_in(col, &self.rows),
        }
    }

    /// 列の型を `rows` から決める: ノートのキーは `Source::kind`、`file.size` は数、formula の列は
    /// `rows` の順で最初の空でない値(数なら数、真偽ならチェック)、ほかの計算の列はテキスト。
    /// 決め方は核の `print::kind_in`(`--print` と同じ)。
    fn kind_in(&self, col: &str, rows: &[RowId]) -> Kind {
        print::kind_in(self.src.as_ref(), col, rows, &|r, c| self.cell(r, c))
    }

    /// CV-9: セルの問題(型に合わない値か、決まり(CE-36)に合わない値)。ノートのキーの列だけを、ためた値を
    /// 重ねた値で見る。計算の列と、評価できない列は問題にしない。
    pub(crate) fn problem(&self, row: &RowId, col: &str) -> Option<Reason> {
        if rules::computed(col) {
            return None;
        }
        let rule = self.prof.resolved.rules.get(col);
        let v = self.prop(row, col);
        // 決まりの無い列で値が無ければ問題は無い(セルの見せ方を引かずに済ませる)。
        if rule.is_none() && v.is_none() {
            return None;
        }
        if !self.prop_column(col) {
            return None;
        }
        rules::problem(self.kind_of(col), rule, v.as_ref())
    }

    /// `cell` がノートのキーのセル(`Shown::Prop`)を返す列か(行によらない。`cell` と同じ分け方)。
    fn prop_column(&self, col: &str) -> bool {
        (self.native_synth().is_none() && self.base.is_none()) || base::shows_prop(col)
    }

    /// `problem` がどの行でも None の列か: 計算の列と、決まりが無く型が文字の列(文字の型にはどの値も合う)。
    /// 行を見る前に列ごと外して、問題の数え上げを軽くする。
    fn never_problem(&self, col: &str) -> bool {
        rules::computed(col)
            || !self.prop_column(col)
            || (!self.prof.resolved.rules.contains_key(col) && self.kind_of(col) == Kind::Text)
    }

    /// SR-35: 列 `col` で部品 `part` を使うか(色を使う表示で、設定が許すとき)。
    pub(crate) fn rich(&self, col: &str, part: mdgrid::cells::Part) -> bool {
        self.color != super::app::ColorMode::None && self.cells.on(col, part, &self.style)
    }

    /// SR-35: 列 `col` の値を札にするか(自動の判定か、設定で強いた列)。
    pub(crate) fn is_select(&self, col: &str) -> bool {
        (self.built.selects.contains(col) || self.cells.forced_chip(col))
            && self.rich(col, mdgrid::cells::Part::Select)
    }

    /// 列の型を名前で引く。ビューに出していない列(カンバンの札の値・詳細の表示の隠した列など)は
    /// `column_kind`(設定の `[types]` か、組み立て直しのときに決めた型)で、表のセルと同じ型にする
    /// (kanban.card-values-shown。日付の形と型の合わない印)。
    pub(crate) fn kind_of(&self, col: &str) -> Kind {
        match self.cols.iter().position(|c| c == col) {
            Some(j) => self.kinds.get(j).copied().unwrap_or(Kind::Text),
            None => self.column_kind(col),
        }
    }

    /// 列の見出し(displayName か id)。ビューに出していない列(まとまり・絞り込み・カンバンの列など)にも、`.base` の
    /// displayName を使う(base-view.default-headings-display-name・base-view.display-name-everywhere)。列の名前を
    /// 見せる所はこれを通す(ノートに書く値・式・設定・`--print` の鍵は id のまま)。
    pub(crate) fn title(&self, col: &str) -> String {
        if let Some(t) = self.built.titles.get(col) {
            return t.clone();
        }
        match &self.base {
            Some(b) => b.base.column_title(col),
            None => base::default_title(col),
        }
    }

    pub(crate) fn slot_key(&self, i: usize) -> Option<SlotKey> {
        Some(match self.slots.get(i)? {
            Slot::Head(g) => SlotKey::Head(self.groups.get(*g)?.0.clone()),
            Slot::Row(r) => SlotKey::Row(self.rows.get(*r)?.clone()),
            Slot::Gap => return None,
        })
    }

    /// スロットを組み直し、表の今の行を鍵で保つ(畳まれて見えなくなれば `fallback` の行へ)。
    /// ガントの畳み(GA-3)から使う: 全部の組み直し(`refresh`)は要らず、行の並べ直しだけでよい。
    pub(crate) fn build_slots_keep_row(&mut self, fallback: &RowId) {
        let old_key = self.slot_key(self.row);
        self.build_slots();
        let find = |app: &Self, k: &SlotKey| {
            (0..app.slots.len()).find(|&i| app.slot_key(i).as_ref() == Some(k))
        };
        let found = old_key
            .and_then(|k| find(self, &k))
            .or_else(|| find(self, &SlotKey::Row(fallback.clone())));
        if let Some(i) = found {
            self.row = i;
        }
        self.scroll_into_view();
    }

    fn build_slots(&mut self) {
        self.lay_slots();
        // NV-30: 下の帯の問題の数は、見えている行(畳んだまとまりの中を除く。跳べる先と同じ)と見えている列で、
        // 並べ直すたびに1回だけ数える(描くたびに数えない)。
        let cols: Vec<&String> = self
            .cols
            .iter()
            .filter(|c| !self.never_problem(c))
            .collect();
        self.built.problems = self
            .slots
            .iter()
            .filter_map(|s| match s {
                Slot::Row(r) => self.rows.get(*r),
                Slot::Head(_) | Slot::Gap => None,
            })
            .map(|r| cols.iter().filter(|c| self.problem(r, c).is_some()).count())
            .sum();
    }

    fn lay_slots(&mut self) {
        self.slots.clear();
        self.ghost_slots.clear();
        if self.groups.is_empty() {
            let shown: Vec<usize> = (0..self.rows.len())
                .filter(|&i| !self.under_folded(&self.rows[i]))
                .collect();
            self.slots.extend(shown.into_iter().map(Slot::Row));
            return;
        }
        // navigation.group-separator: 横線の区切りは、空きの行の所に引く(group_gap を書かなくても行を取る)。
        let gap =
            self.shows(Item::GroupGap) || super::look::groups(self) == mdgrid::style::Groups::Rule;
        let mut slots = Vec::new();
        let mut ghost_slots = HashMap::new();
        for (g, (h, range)) in self.groups.iter().enumerate() {
            if gap && g > 0 {
                slots.push(Slot::Gap);
            }
            slots.push(Slot::Head(g));
            if !self.folded.contains(h) {
                for i in range.clone() {
                    // navigation.parent-child-away-mark: 行の上に添えた薄い親の行(畳んだ親の下なら出さない)。
                    if let Some(gs) = self.tree_ghosts.get(&self.rows[i]) {
                        for (k, gh) in gs.iter().enumerate() {
                            if !self.under_folded(&gh.row) {
                                ghost_slots.insert(slots.len(), (i, k));
                                slots.push(Slot::Gap);
                            }
                        }
                    }
                    if !self.under_folded(&self.rows[i]) {
                        slots.push(Slot::Row(i));
                    }
                }
            }
        }
        self.slots = slots;
        self.ghost_slots = ghost_slots;
    }

    /// navigation.parent-child-away-mark: 画面の行 `slot` が添えた薄い行なら、その親。
    pub(crate) fn ghost_at(&self, slot: usize) -> Option<&Ghost> {
        let &(i, k) = self.ghost_slots.get(&slot)?;
        self.tree_ghosts.get(self.rows.get(i)?)?.get(k)
    }

    /// 行と列を組み立て直す。選んだ行は鍵で保ち(BV-10)、列の順は保って新しい列を右に足す。
    /// 評価できない filters のビューは開かず、行も列も空にして理由を持つ(BV-7)。
    pub(crate) fn refresh(&mut self) {
        // NV-9: 頻度表は開いたときの行で数えたので、組み直したら閉じる(件数が今の行と合わなくなる)。
        self.close_freq_on_regrid();
        let old_key = self.slot_key(self.row);
        let old_row = self.row;
        let selected_col = self.cols.get(self.col).cloned();
        let grid = match self.build_grid() {
            Ok(g) => {
                self.view_error = None;
                g
            }
            Err(e) => {
                self.view_error = Some(e);
                Grid {
                    columns: Vec::new(),
                    rows: Vec::new(),
                    groups: Vec::new(),
                    notes: Vec::new(),
                    marked: 0,
                    summaries: Vec::new(),
                    summary_labels: Vec::new(),
                }
            }
        };
        let ids: HashSet<&String> = grid.columns.iter().map(|c| &c.id).collect();
        self.cols.retain(|c| ids.contains(c));
        let mut have: HashSet<String> = self.cols.iter().cloned().collect();
        // 隠した列(NV-4)は足さない。
        have.extend(self.hidden.iter().map(|(c, _, _)| c.clone()));
        for c in &grid.columns {
            if !have.contains(&c.id) {
                // SR-12: 見た目の状態の並び・隠す列を当て、状態に無い列は右に足す。
                self.add_column(&c.id);
            }
        }
        self.keep_one_column();
        self.built.titles = grid
            .columns
            .iter()
            .map(|c| (c.id.clone(), c.title.clone()))
            .collect::<HashMap<_, _>>();
        self.built.natural = grid.columns.iter().map(|c| c.id.clone()).collect();
        if let Some(c) = selected_col {
            if let Some(i) = self.cols.iter().position(|x| *x == c) {
                self.col = i;
            }
        }
        self.col = self.col.min(self.cols.len().saturating_sub(1));
        // 列の型は、組み立て直しの前に `.base` の結果の行の全部から一度だけ決める(表の寄せとビューの設定で
        // 同じ型。前の表や見えている行によらない)。
        let mut kind_cols: Vec<&str> = grid.columns.iter().map(|c| c.id.as_str()).collect();
        kind_cols.extend(self.settings.filters.iter().map(|c| c.col.as_str()));
        kind_cols.extend(self.settings.sorts.iter().map(|(c, _)| c.as_str()));
        if let Group::By { col, .. } = &self.settings.group {
            kind_cols.push(col);
        }
        // kanban.card-values-shown: 札に出す列(ビューに無い列も)は、表のセルと同じ型で見せる。
        if let Some((k, _)) = &self.kanban_spec {
            kind_cols.extend(k.card.iter().map(String::as_str));
        }
        let col_kinds: HashMap<String, Kind> = kind_cols
            .into_iter()
            .map(|c| (c.to_string(), self.kind_in(c, &grid.rows)))
            .collect();
        // 前と同じ表(列・行の数・ためた変更の数・色・設定)なら数え直さない(絞り込みの1文字ごとの組み直しを軽く)。
        let key = SelectsKey {
            cols: grid.columns.iter().map(|c| c.id.clone()).collect(),
            rows: grid.rows.len(),
            changes: self.changes.count(),
            color: self.color != super::app::ColorMode::None,
            cells: self.cells.clone(),
            done: self.progress.done,
            view: self.view_index(),
            data_gen: self.data_gen,
            types: self.prof.resolved.types.clone(),
        };
        if self.built.selects_key.as_ref() != Some(&key) {
            // SR-35: 自動の札の列(文字の列で、くり返しのある短い値。リンクの列と計算の列は除く)。
            // 部品を使わない列(色なし・plain・select = false)は数えない。行は流して読み、決まったら止める。
            // screen.rich-cells-table-wide: 数える行は今のビューの行でなく表の全部の行(`.base` の全体の絞り込みを
            // 通った行)。同じ表の同じ列は、どのビューでも同じ見せ方になる。
            let table_rows = self.table_rows();
            let selects: std::collections::HashSet<String> = grid
                .columns
                .iter()
                .map(|c| c.id.as_str())
                .filter(|c| {
                    col_kinds.get(*c) == Some(&Kind::Text)
                        // CE-35: 設定で文字でない型にした列は札にしない。
                        && self
                            .prof
                            .resolved
                            .types
                            .get(*c)
                            .is_none_or(|k| *k == Kind::Text)
                        && !c.starts_with("file.")
                        && !c.starts_with("formula.")
                })
                .filter(|c| self.rich(c, mdgrid::cells::Part::Select))
                // 読み込みの途中は数えない(読み終えたときに一度。BV-16 の組み直しを軽く)。
                .filter(|_| self.progress.done)
                .filter(|c| {
                    let vals = table_rows
                        .iter()
                        .filter_map(|r| match self.src.get(r, c).value {
                            // リンクの値は札の列にしない(改行入りの値として渡すと、すぐ「札でない」に決まる)。
                            Some(mdgrid::source::Value::Str(s))
                                if mdgrid::relations::parse(&s).is_some() =>
                            {
                                Some("\n".to_string())
                            }
                            Some(mdgrid::source::Value::Str(s)) => Some(s),
                            _ => None,
                        });
                    mdgrid::cells::looks_like_select(vals)
                })
                .map(str::to_string)
                .collect();
            self.built.selects = selects;
            self.built.selects_key = Some(key);
        }
        self.built.col_kinds = col_kinds;
        // NV-20: `.base` → ビューの設定 → 簡易の絞り込み・同じ値 → 一時的な並べ替え → 直した行の留め。
        let (rows, groups) = self.apply_settings(grid.rows, grid.groups);
        // NV-30: 問題のある行だけの絞り込み(overlay の passes)は表の列の型を使う。
        self.kinds = self.cols.iter().map(|c| self.column_kind(c)).collect();
        let (rows, groups) = self.overlay(rows, groups);
        self.rows = rows;
        self.groups = groups;
        self.built.label_prefix = common_folder(self.src.rows().iter().map(|r| self.src.label(r)));
        // BV-14・BV-7: 画面に印の無い未対応の理由(集計・並べ替え)は、開いたとき(理由が変わったとき)に
        // 下の行へ一度出す(セルを選んでいると案内に隠れるため)。列の理由はセルの `?` と案内で見える。
        // ほかの知らせが出ていれば上書きしない。
        let quiet = &grid.notes[grid.marked.min(grid.notes.len())..];
        if grid.notes != self.notes && !quiet.is_empty() && self.message.is_none() {
            self.message = Some(Msg::HintUnsupported.fill(&[&quiet.join(" / ")]));
        }
        self.notes = grid.notes;
        self.built.summary_labels = grid.summary_labels.into_iter().collect();
        self.built.group_summaries = self
            .groups
            .iter()
            .map(|(_, r)| {
                if grid.summaries.is_empty() {
                    Vec::new()
                } else {
                    self.compute_summaries_in(&grid.summaries, &self.rows[r.clone()])
                }
            })
            .collect();
        self.built.summaries = self.compute_summaries_in(&grid.summaries, &self.rows);
        self.build_slots();
        let found = old_key
            .and_then(|k| (0..self.slots.len()).find(|&i| self.slot_key(i).as_ref() == Some(&k)));
        self.row = found.unwrap_or_else(|| old_row.min(self.slots.len().saturating_sub(1)));
        self.step_off_gap(1);
        self.kinds = self.cols.iter().map(|c| self.column_kind(c)).collect();
        self.scroll_into_view();
        self.guard_input();
    }

    /// BV-14: 集計を行 `rows`(今の行か、まとまりの行。ビューの設定・簡易の絞り込みのあと)で計算する。ノートの
    /// キーはためた値を重ねた値、計算の列は画面の値、評価できない式は空。列ごとに行を1回だけ走査する。
    fn compute_summaries_in(
        &self,
        list: &[(String, Summary)],
        rows: &[RowId],
    ) -> Vec<(String, Summary, Val)> {
        list.iter()
            .map(|(col, s)| {
                let values = rows.iter().map(|r| match self.cell(r, col) {
                    Shown::Computed(v) => v,
                    Shown::Unsupported(_) => Val::Null,
                    Shown::Prop(_) => self.prop(r, col).map_or(Val::Null, |v| to_val(&v)),
                });
                let v = summary::compute(*s, values);
                (col.clone(), *s, v)
            })
            .collect()
    }

    /// 組み立てた行に、簡易の絞り込み・同じ値の絞り込み(NV-2・NV-8)と一時的な並べ替え(NV-3)を重ね、
    /// 値を直した行(`stay`)を元の位置(前の表のまとまりと、その中の位置)に留める(NV-12)。
    /// 留めた行のうち本来の位置と違う行を `held` に入れる(印を付ける)。
    fn overlay(
        &mut self,
        rows: Vec<RowId>,
        groups: Vec<(String, std::ops::Range<usize>)>,
    ) -> (Vec<RowId>, Vec<(String, std::ops::Range<usize>)>) {
        let grouped = !groups.is_empty();
        let mut segs: Vec<(String, Vec<RowId>)> = if grouped {
            groups
                .into_iter()
                .map(|(h, r)| (h, rows[r].to_vec()))
                .collect()
        } else {
            vec![(String::new(), rows)]
        };
        // condition.hide-always: いつも隠す条件の行は、絞る前の行に数えない(`.base` の絞り込みと同じ段)。
        self.drop_hidden(&mut segs);
        let narrowed = self.filter.is_some()
            || !self.same.is_empty()
            || self.only_problems
            || self.cond_narrowing();
        // NV-23: 検索の欄の「N/M行」の M(絞る前の行の数)。
        self.unfiltered = segs.iter().map(|(_, rs)| rs.len()).sum();
        for (_, rs) in &mut segs {
            if narrowed {
                rs.retain(|r| self.passes(r));
            }
            if let Some((col, desc)) = &self.sort {
                let mut keyed: Vec<(super::columns::SortKey, RowId)> =
                    rs.drain(..).map(|r| (self.sort_key(&r, col), r)).collect();
                keyed.sort_by(|a, b| super::columns::sort_cmp(&a.0, &b.0, *desc));
                rs.extend(keyed.into_iter().map(|(_, r)| r));
            }
        }
        // NV-27: 親子で並べるなら、まとまりの中で親の下に子を並べ直す。直した行の留め(NV-12)より前に
        // 並べ直し、留めは前の表と同じ親子の並びで比べる(子を持つ行がずれて見えないため)。
        let flat: Vec<RowId> = segs.iter().flat_map(|(_, rs)| rs.iter().cloned()).collect();
        let mut at = 0;
        let ranges: Vec<(String, std::ops::Range<usize>)> = segs
            .iter()
            .map(|(h, rs)| {
                let r = at..at + rs.len();
                at += rs.len();
                (h.clone(), r)
            })
            .collect();
        let (flat, ranges) = self.arrange_tree(flat, ranges);
        let segs_tree: Vec<(String, Vec<RowId>)> = ranges
            .into_iter()
            .map(|(h, r)| (h, flat[r].to_vec()))
            .collect();
        let mut segs = segs_tree;
        self.held.clear();
        if !self.stay.is_empty() {
            self.keep_stay(&mut segs);
        }
        segs.retain(|(_, rs)| !rs.is_empty() || !grouped);
        let mut out_rows = Vec::new();
        let mut out_groups = Vec::new();
        for (h, rs) in segs {
            let start = out_rows.len();
            out_rows.extend(rs);
            if grouped {
                out_groups.push((h, start..out_rows.len()));
            }
        }
        (out_rows, out_groups)
    }

    /// NV-12: `stay` の行を、前の表(`self.rows`・`self.groups`)での位置に戻す。
    fn keep_stay(&mut self, segs: &mut Vec<(String, Vec<RowId>)>) {
        // 前の表での位置(まとまりの添字・見出し・中の位置)。
        let mut old: Vec<(usize, String, usize, RowId)> = Vec::new();
        let old_groups: Vec<(String, std::ops::Range<usize>)> = if self.groups.is_empty() {
            vec![(String::new(), 0..self.rows.len())]
        } else {
            self.groups.clone()
        };
        for (g, (h, range)) in old_groups.iter().enumerate() {
            for (k, i) in range.clone().enumerate() {
                if let Some(r) = self.rows.get(i).filter(|r| self.stay.contains(*r)) {
                    old.push((g, h.clone(), k, r.clone()));
                }
            }
        }
        if old.is_empty() {
            return;
        }
        // 本来の位置(組み立てたままの位置)を覚えてから抜く。消えたノートは留めない。
        let mut natural: HashMap<RowId, (String, usize)> = HashMap::new();
        let mut gone: Vec<&RowId> = Vec::new();
        for (_, _, _, r) in &old {
            let at = segs
                .iter()
                .find_map(|(sh, rs)| rs.iter().position(|x| x == r).map(|k| (sh.clone(), k)));
            match at {
                Some(p) => {
                    natural.insert(r.clone(), p);
                }
                None => gone.push(r),
            }
        }
        let alive: HashSet<RowId> = if gone.is_empty() {
            HashSet::new()
        } else {
            self.src.rows().into_iter().collect()
        };
        // 抜くのは前の表にあった留める行だけ(前の表に無かった行は戻す位置が無いので、組み立てたままの位置に置く)。
        let held_rows: HashSet<RowId> = old.iter().map(|(_, _, _, r)| r.clone()).collect();
        for (_, rs) in segs.iter_mut() {
            rs.retain(|r| !held_rows.contains(r));
        }
        for (g, h, k, r) in old {
            if !natural.contains_key(&r) && !alive.contains(&r) {
                continue;
            }
            let si = if let Some(i) = segs.iter().position(|(sh, _)| *sh == h) {
                i
            } else {
                let at = g.min(segs.len());
                segs.insert(at, (h.clone(), Vec::new()));
                at
            };
            let rs = &mut segs[si].1;
            let at = k.min(rs.len());
            rs.insert(at, r.clone());
            if natural.get(&r) != Some(&(h, at)) {
                self.held.insert(r);
            }
        }
    }

    /// 組み立て直しのあと、入力ボックスの行が選んだ行でなくなっていたら(絞り込みから外れた・畳んだ
    /// まとまりに入った・消えた)、入力を閉じて理由を出す。見えていない行に書かないため。
    pub(crate) fn guard_input(&mut self) {
        let Some(i) = &self.input else {
            return;
        };
        // 新しいノートの入力(CE-25)は書き先の行を持たない。
        if self.note.flow.is_some() || self.cur_row().as_ref() == Some(&i.row) {
            return;
        }
        // 詳細の表示から開いた入力は、詳細の表示の行に確定する(表の選択とは別)。
        if self.detail.as_ref().is_some_and(|d| d.row == i.row) {
            return;
        }
        let label = self.src.label(&i.row);
        self.input = None;
        self.close_input();
        self.message = Some(Msg::InputClosedRowGone.fill(&[&label]));
    }
    /// 選んだ行のノート。見出しの行なら None。
    pub(crate) fn cur_row(&self) -> Option<RowId> {
        match self.slots.get(self.row)? {
            Slot::Row(r) => self.rows.get(*r).cloned(),
            Slot::Head(_) | Slot::Gap => None,
        }
    }

    /// 選んだ行が見出しなら、そのグループの添字。
    pub(crate) fn cur_head(&self) -> Option<usize> {
        match self.slots.get(self.row)? {
            Slot::Head(g) => Some(*g),
            Slot::Row(_) | Slot::Gap => None,
        }
    }

    /// SR-30: 選んだ行が見出しの上の空きか、添えた薄い行(navigation.parent-child-away-mark)なら、`dir`(1 なら下、
    /// -1 なら上)の向きに選べる行まで進める。その向きに無ければ(畳んだ子の上の薄い行が最後のときなど)逆の向きへ。
    pub(crate) fn step_off_gap(&mut self, dir: isize) {
        let passive = |app: &Self, i: usize| app.slots.get(i) == Some(&Slot::Gap);
        if !passive(self, self.row) {
            return;
        }
        for d in [dir, -dir] {
            let mut i = self.row;
            while passive(self, i) {
                match i.checked_add_signed(d).filter(|&j| j < self.slots.len()) {
                    Some(j) => i = j,
                    None => break,
                }
            }
            if !passive(self, i) {
                self.row = i;
                return;
            }
        }
    }

    /// NV-27: 親子で並べるなら、まとまりごとに親の下に子を前順に並べ直し、行ごとの深さ・子の有無を持つ。
    /// 親は親のキーの値(リストなら先頭)のリンクの行き先のノート(REL-1 と同じ解き方。`tree_parent`)。
    /// 親のキーはビューの設定か、印の children(navigation.parent-child-config。`tree_key`)。
    fn arrange_tree(
        &mut self,
        rows: Vec<RowId>,
        groups: Vec<(String, std::ops::Range<usize>)>,
    ) -> (Vec<RowId>, Vec<(String, std::ops::Range<usize>)>) {
        self.tree.clear();
        self.tree_ghosts.clear();
        self.tree_lift.clear();
        self.wbs_num.clear();
        self.wbs_pct.clear();
        let Some(key) = self.tree_key() else {
            return (rows, groups);
        };
        let parent = |r: &RowId| -> Option<RowId> { self.tree_parent(r, &key) };
        let ranges: Vec<(String, std::ops::Range<usize>)> = if groups.is_empty() {
            vec![(String::new(), 0..rows.len())]
        } else {
            groups.clone()
        };
        let wbs = self.settings.wbs.clone();
        let mut out = Vec::with_capacity(rows.len());
        let mut nodes = Vec::with_capacity(rows.len());
        let mut nums = HashMap::new();
        let mut pcts = HashMap::new();
        let mut ghosts: HashMap<RowId, Vec<Ghost>> = HashMap::new();
        let mut lift: HashMap<RowId, usize> = HashMap::new();
        // navigation.parent-child-away-mark: グループ分けのとき、今の表の行(まとまりの外の親を探す)。
        let all: HashSet<&RowId> = if groups.is_empty() {
            HashSet::new()
        } else {
            rows.iter().collect()
        };
        for (_, range) in &ranges {
            let members = &rows[range.clone()];
            // 親が今の表の別のまとまりにある行の前に、その親(と、このまとまりに無いその上の祖先)を薄い行として
            // 差し込んで並べる。差し込んだ行は親子の並びにだけ使い、行には入れない。
            let mut added: HashSet<RowId> = HashSet::new();
            let input: Vec<RowId> = if all.is_empty() {
                members.to_vec()
            } else {
                let here: HashSet<&RowId> = members.iter().collect();
                let mut seq = Vec::with_capacity(members.len());
                for r in members {
                    let mut chain: Vec<RowId> = Vec::new();
                    let mut cur = parent(r);
                    while let Some(p) = cur {
                        if p == *r
                            || here.contains(&p)
                            || !all.contains(&p)
                            || added.contains(&p)
                            || chain.contains(&p)
                            || chain.len() > rows.len()
                        {
                            break;
                        }
                        cur = parent(&p);
                        chain.push(p);
                    }
                    for p in chain.into_iter().rev() {
                        added.insert(p.clone());
                        seq.push(p);
                    }
                    seq.push(r.clone());
                }
                seq
            };
            let group = mdgrid::tree::order(&input, parent);
            // NV-28: 番号はまとまりごとに 1 から(添えた行も数える)。子の無い行の割合は対応表の値(無ければ 0)。
            let (gnums, gpcts) = match &wbs {
                Some(w) => {
                    let leaf = |r: &RowId| -> u8 {
                        match self.prop(r, &w.key) {
                            Some(Value::Str(s)) => w.of(s.trim()).map_or(0, |m| m.percent),
                            _ => 0,
                        }
                    };
                    (
                        mdgrid::tree::numbers(&group),
                        mdgrid::tree::progress(&group, leaf),
                    )
                }
                None => (HashMap::new(), HashMap::new()),
            };
            let up: HashMap<&RowId, &RowId> = group
                .iter()
                .filter_map(|n| n.parent.as_ref().map(|p| (&n.row, p)))
                .collect();
            let mut waiting: Vec<Ghost> = Vec::new();
            for n in &group {
                if added.contains(&n.row) {
                    waiting.push(Ghost {
                        row: n.row.clone(),
                        depth: n.depth,
                        kids: n.kids,
                        num: gnums.get(&n.row).cloned(),
                        pct: gpcts.get(&n.row).copied(),
                    });
                    continue;
                }
                if !waiting.is_empty() {
                    ghosts.insert(n.row.clone(), std::mem::take(&mut waiting));
                }
                // 祖先のうち添えた行の数(ガントの字下げ)。
                let mut k = 0;
                let mut cur = up.get(&n.row);
                let mut steps = 0;
                while let Some(p) = cur {
                    if added.contains(*p) {
                        k += 1;
                    }
                    steps += 1;
                    if steps > group.len() {
                        break;
                    }
                    cur = up.get(*p);
                }
                if k > 0 {
                    lift.insert(n.row.clone(), k);
                }
                if let Some(v) = gnums.get(&n.row) {
                    nums.insert(n.row.clone(), v.clone());
                }
                if let Some(v) = gpcts.get(&n.row) {
                    pcts.insert(n.row.clone(), *v);
                }
            }
            for n in group {
                if added.contains(&n.row) {
                    continue;
                }
                out.push(n.row.clone());
                nodes.push(n);
            }
        }
        self.tree_ghosts = ghosts;
        self.tree_lift = lift;
        self.wbs_num = nums;
        self.wbs_pct = pcts;
        self.tree = nodes.into_iter().map(|n| (n.row.clone(), n)).collect();
        (out, groups)
    }

    /// NV-27: 行の祖先に畳んだ親があるか。
    pub(crate) fn under_folded(&self, row: &RowId) -> bool {
        if self.tree_folded.is_empty() {
            return false;
        }
        let mut cur = self.tree.get(row).and_then(|n| n.parent.as_ref());
        let mut steps = 0;
        while let Some(p) = cur {
            if self.tree_folded.contains(p) {
                return true;
            }
            steps += 1;
            if steps > self.tree.len() {
                return false;
            }
            cur = self.tree.get(p).and_then(|n| n.parent.as_ref());
        }
        false
    }

    /// NV-27 の `z`: 選んだ行が子を持てば、その子孫を畳む・開く(選んだ行はそのまま)。
    pub(crate) fn toggle_tree(&mut self) {
        if self.tree_key().is_none() {
            let o = self.key_of(
                super::keymap::Mode::Table,
                super::keymap::Action::ViewSettings,
            );
            self.message = Some(Msg::TreeOff.fill(&[&o]));
            return;
        }
        let Some(r) = self.cur_row() else {
            return;
        };
        // navigation.parent-child-away-fold: 子が別のまとまりにしか無い親(そこでは薄い行)も、本物の行で畳める。
        let has_kids = self.tree.get(&r).is_some_and(|n| n.has_kids)
            || self.tree.values().any(|n| n.parent.as_ref() == Some(&r));
        if !has_kids {
            // 子の無い行の親が薄い行なら、その親を畳む(薄い行は選べないので、子の側から畳む口)。
            match self.away_parent(&r) {
                Some(p) => {
                    self.toggle_away(&p);
                    let key = self.key_of(
                        super::keymap::Mode::Table,
                        super::keymap::Action::ToggleTree,
                    );
                    let name = self.src.label(&p);
                    self.message = Some(Msg::TreeAwayFolded.fill(&[&name, &key]));
                }
                None => self.message = Some(Msg::TreeNoKids.into()),
            }
            return;
        }
        if !self.tree_folded.remove(&r) {
            self.tree_folded.insert(r.clone());
        }
        self.build_slots();
        if let Some(i) =
            (0..self.slots.len()).find(|&i| self.slot_key(i) == Some(SlotKey::Row(r.clone())))
        {
            self.row = i;
        }
        self.scroll_into_view();
    }

    /// `_`(navigation.fold-all): 畳んだ所が1つでもあれば全部開く。無ければ、まとまりのある表はまとまりを全部、
    /// 無い表は子のある行を全部畳む。選んでいた行が隠れたら、その行を隠した見出しか親へ移る。
    pub(crate) fn fold_all(&mut self) {
        let old_key = self.slot_key(self.row);
        let old_group = match self.slots.get(self.row) {
            Some(Slot::Row(r)) => self.groups.iter().position(|(_, range)| range.contains(r)),
            Some(Slot::Head(g)) => Some(*g),
            _ => None,
        };
        let cur = self.cur_row();
        if !self.folded.is_empty() || !self.tree_folded.is_empty() {
            self.folded.clear();
            self.tree_folded.clear();
        } else if !self.groups.is_empty() {
            self.folded = self.groups.iter().map(|(h, _)| h.clone()).collect();
        } else {
            self.tree_folded = self
                .tree
                .iter()
                .filter(|(_, n)| n.has_kids)
                .map(|(r, _)| r.clone())
                .collect();
            if self.tree_folded.is_empty() {
                self.message = Some(Msg::FoldAllNothing.into());
                return;
            }
        }
        self.build_slots();
        let find = |app: &Self, k: &SlotKey| {
            (0..app.slots.len()).find(|&i| app.slot_key(i).as_ref() == Some(k))
        };
        let kept = old_key.as_ref().and_then(|k| find(self, k));
        // 隠れた行は、一番上の祖先(畳んだ親)か、まとまりの見出しへ。
        let top = cur.map(|mut r| {
            while let Some(p) = self.tree.get(&r).and_then(|n| n.parent.clone()) {
                r = p;
            }
            SlotKey::Row(r)
        });
        let head = old_group.and_then(|g| self.slots.iter().position(|s| *s == Slot::Head(g)));
        self.row = kept
            .or_else(|| top.as_ref().and_then(|k| find(self, k)))
            .or(head)
            .unwrap_or(0)
            .min(self.slots.len().saturating_sub(1));
        self.scroll_into_view();
    }

    /// navigation.parent-child-away-fold: 行 `r` の親が、`r` のまとまりに薄い行として添えた親(今の表の別の
    /// まとまりの行)なら、その親。
    fn away_parent(&self, r: &RowId) -> Option<RowId> {
        let p = self.tree.get(r)?.parent.clone()?;
        let group_of = |x: &RowId| {
            let i = self.rows.iter().position(|y| y == x)?;
            self.groups.iter().position(|(_, range)| range.contains(&i))
        };
        (group_of(r)? != group_of(&p)?).then_some(p)
    }

    /// navigation.parent-child-away-fold: 薄い行として添えた親 `p` の下を畳む・開く。選んでいた行が隠れたら、
    /// 薄い行のすぐ下(無ければ上)の選べる行へ移る。
    pub(crate) fn toggle_away(&mut self, p: &RowId) {
        let old_key = self.slot_key(self.row);
        let old_row = self.row;
        if !self.tree_folded.remove(p) {
            self.tree_folded.insert(p.clone());
        }
        self.build_slots();
        let kept = old_key
            .and_then(|k| (0..self.slots.len()).find(|&i| self.slot_key(i).as_ref() == Some(&k)));
        if let Some(i) = kept {
            self.row = i;
        } else {
            // 選んでいた行にいちばん近い、`p` の薄い行から選べる行へ。
            let ghost = (0..self.slots.len())
                .filter(|&i| self.ghost_at(i).is_some_and(|g| g.row == *p))
                .min_by_key(|&i| i.abs_diff(old_row));
            self.row = ghost
                .unwrap_or(old_row)
                .min(self.slots.len().saturating_sub(1));
            self.step_off_gap(1);
        }
        self.scroll_into_view();
    }

    /// 見出しの行のグループを開閉する(SR-2)。見出しの行は選んだまま。
    pub(crate) fn toggle_group(&mut self, g: usize) {
        let Some((h, _)) = self.groups.get(g) else {
            return;
        };
        let h = h.clone();
        if !self.folded.remove(&h) {
            self.folded.insert(h);
        }
        self.build_slots();
        if let Some(i) = self.slots.iter().position(|s| *s == Slot::Head(g)) {
            self.row = i;
        }
        self.scroll_into_view();
    }

    /// groupBy の列の見出し(見出しの行に出す)。ビューの設定でまとめ直したら、その列(NV-15)。
    pub(crate) fn group_title(&self) -> Option<String> {
        // base-view.default-headings-display-name: ビューに出していない列でも、`.base` の displayName を使う。
        Some(self.title(&self.group_col()?))
    }

    /// `.base` を開く(CLI-1・CLI-2)。`view` は先頭(BV-13)か `--view` で選んだビュー。
    pub fn set_base(&mut self, base: Base, name: String, view: usize) {
        self.base = Some(BaseFile { base, name, view });
        if let Some(s) = &mut self.store {
            s.shown = false;
        }
        self.select_view(view);
    }

    /// 選んだビューで表を初めから組む(BV-13・SR-12)。列の順・幅・畳んだグループは選んだビューの
    /// 見た目の状態から(無ければ初めから)、選択と一時的な並べ替えは初めから。どのビューかは呼ぶ側
    /// (native_views.rs の `select_view`)が先に決める。
    pub(crate) fn reset_view(&mut self) {
        self.cols.clear();
        self.widths.clear();
        self.folded.clear();
        // navigation.parent-child-fold-remember: 畳んだ親もビューごと。
        self.tree_folded.clear();
        // 列と行の一時的な状態もビューごと(NV-3・NV-4・NV-5・NV-8・NV-12)。簡易の絞り込みの語は残す。
        self.hidden.clear();
        self.frozen = 0;
        self.sort = None;
        self.same.clear();
        self.same_mark = None;
        // navigation.filter-stack: 同じ値の絞り込みはビューごとなので、戻す段もビューを替えたら捨てる。
        self.narrow_back.clear();
        self.narrow_settled = self.narrow_now();
        self.marked.clear();
        self.anchor = None;
        self.stay.clear();
        self.row = 0;
        self.col = 0;
        self.top = 0;
        self.left = 0;
        self.slots.clear();
        self.restore_state();
        self.refresh();
    }

    /// `<` `>`: 選んだ列の幅を1桁変える(SR-3・NV-4)。最小は1、最大は値の列に使える幅。
    pub(crate) fn resize_column(&mut self, delta: isize) {
        let Some(col) = self.cols.get(self.col).cloned() else {
            return;
        };
        let lay = super::view::layout(self);
        let now = lay.widths.get(self.col).copied().unwrap_or(1);
        let w = (now as isize + delta).max(1) as usize;
        self.set_width(&col, w);
    }

    /// 列の幅を決める(手で決めた幅。CV-5 の上限は当てない)。
    pub(crate) fn set_width(&mut self, col: &str, w: usize) {
        let max = super::view::max_column_width(self);
        self.widths.insert(col.to_string(), w.clamp(1, max.max(1)));
        self.scroll_into_view();
    }

    /// ノートの欄の幅を決める(screen.note-column-drag-width)。最小は1、最大は値の列に1桁を残す幅。
    pub(crate) fn set_note_width(&mut self, w: usize) {
        let max = super::view::max_note_width(self);
        self.widths
            .insert(super::view::NOTE_WIDTH_KEY.to_string(), w.clamp(1, max));
        self.scroll_into_view();
    }

    /// `{` `}`: ノートの欄の幅を1桁変える(screen.note-column-key-width)。名前を出さない表では何もしない。
    pub(crate) fn resize_note(&mut self, delta: isize) {
        if super::view::label_hidden(self) {
            return;
        }
        let now = super::view::layout(self).label_w;
        self.set_note_width((now as isize + delta).max(1) as usize);
    }

    /// `=`: このビューの手で決めた幅(値の列とノートの欄)を捨てて、自動の幅に戻す(screen.auto-width)。
    pub(crate) fn auto_width(&mut self) {
        self.widths.clear();
        self.scroll_into_view();
    }

    /// ドラッグの途中(SR-3): 境界がマウスの位置に来るよう幅を変える。
    pub fn drag(&mut self, x: u16) {
        let Some(d) = self.drag else {
            return;
        };
        if d.col == NOTE_COL {
            let w = (x as usize).saturating_sub(d.x0);
            return self.set_note_width(w);
        }
        let Some(col) = self.cols.get(d.col).cloned() else {
            return;
        };
        let w = (x as usize).saturating_sub(d.x0).max(1);
        self.set_width(&col, w);
    }

    /// ドラッグの終わり。
    pub fn release(&mut self) {
        self.drag = None;
    }
}

/// SR-29: パスの並びに共通のフォルダ(フォルダの区切りの単位で、末尾の `/` まで)。無ければ空。
pub(crate) fn common_folder(labels: impl Iterator<Item = String>) -> String {
    let mut common: Option<String> = None;
    for l in labels {
        let dir = l.rfind('/').map_or("", |i| &l[..=i]);
        let next = match &common {
            None => dir.to_string(),
            Some(c) => {
                let end = c
                    .match_indices('/')
                    .map(|(i, _)| i + 1)
                    .take_while(|&e| dir.as_bytes().get(..e) == Some(&c.as_bytes()[..e]))
                    .last()
                    .unwrap_or(0);
                c[..end].to_string()
            }
        };
        let done = next.is_empty();
        common = Some(next);
        if done {
            break;
        }
    }
    common.unwrap_or_default()
}

/// 組み立てた表から決めた値(App が持つ。組み立て直しのたびに grid.rs が決め直す)。
#[derive(Default)]
pub(crate) struct Built {
    /// CE-28: 起動の間だけ足した列(どのノートにも無いキー)。どのビューでも表の右に出す。
    pub extra_cols: Vec<String>,
    /// 表の下の集計(列の id・集計・今の行で計算した値。BV-14)。空なら集計の行を出さない。
    pub summaries: Vec<(String, mdgrid::summary::Summary, mdgrid::expr::Val)>,
    /// base-view.summaries-per-group: まとまりごとの集計(`App::groups` と同じ順。各まとまりの行で計算した値)。
    /// まとまりの無い表か集計の無いビューでは空。
    pub group_summaries: Vec<Vec<(String, mdgrid::summary::Summary, mdgrid::expr::Val)>>,
    /// base-view.summary-labels: 集計の名前を書き換えた列(列の id → 見せる名前)。
    pub summary_labels: HashMap<String, String>,
    /// 列の id → 見出し(displayName。BV-5)。
    pub titles: HashMap<String, String>,
    /// 組み立てた表の列の並び(見た目の状態を当てる前。screen.state-store-arranged-only の比べる相手)。
    pub natural: Vec<String>,
    /// SR-29: 読み込んだ全部の行に共通のフォルダ(末尾の `/` まで)。左のノートの欄はこれを除いて出す。
    pub label_prefix: String,
    /// 列の id → 型。組み立て直しのたびに `.base` の結果の行の全部から決める(kinds とビューの設定が引く)。
    pub col_kinds: HashMap<String, Kind>,
    /// SR-35: 種類の少ない短い文字の列(自動の札)。結果の行の全部から決める。
    pub selects: std::collections::HashSet<String>,
    /// selects を決めたときの表(同じなら数え直さない)。
    pub selects_key: Option<SelectsKey>,
    /// NV-30: 今の表(行と見えている列)の問題(CV-9)の数。
    pub problems: usize,
}

/// 札の列を決めたときの表の形(SR-35)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectsKey {
    cols: Vec<String>,
    rows: usize,
    changes: usize,
    color: bool,
    cells: mdgrid::cells::Cells,
    done: bool,
    view: usize,
    data_gen: u64,
    /// CE-35: 設定で決めた列の型(型を変えたら札の列を数え直す)。
    types: std::collections::BTreeMap<String, Kind>,
}
