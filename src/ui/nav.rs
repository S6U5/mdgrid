//! 移動・検索・簡易の絞り込み・選択・同じ値(`impl App` の続き)。
//! NV-1(`/`・`n` `N`・smartcase・一致の強調)、NV-2(`\` の簡易の絞り込み)、NV-5(Space・`v`・Shift+矢印・
//! Ctrl+A・Esc)、NV-7(`0` `$`・Ctrl+D / Ctrl+U)、NV-8(`*` の強調・`,` の絞り込み)、SR-18(Esc の二段)。
//! 絞り込みと並べ替えを表に重ねるのは grid.rs(`overlay`)。

use super::app::App;
use super::cell::{shown, val_text};
use super::grid::{value_of, Slot};
use super::input::new_value_text;
use super::keymap::{Action, Mode};
use mdgrid::base::Shown;
use mdgrid::i18n::Msg;
use mdgrid::print::value_plain;
use mdgrid::print::{self, PrintCell};
use mdgrid::source::RowId;
use std::collections::HashSet;

/// `--pick` で選んでいる間にエディタで開こうとしたときの文(OUT-3・WB-15)。
pub(crate) const PICK_NO_EDITOR: Msg = Msg::PickNoEditor;

/// 下の行の入力(検索 NV-1・簡易の絞り込み NV-2)。
pub(crate) struct Prompt {
    pub text: String,
    /// 開いたときの選択(検索の取り消しで戻る)と、検索の語。
    origin: (usize, usize, usize, Option<String>),
}

/// 同じ値の行だけに絞る条件の1つ(NV-8 の `,`・NV-9 の頻度表)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Same {
    pub col: String,
    /// 値(空の文字は値の無い行)。
    pub value: String,
    /// 値の鍵(NV-19 の数え方。リストは要素ごと、空は値の無い行)で比べる(頻度表から)。false は素の値の文字で比べる(`,`)。
    pub by_keys: bool,
    /// リストの列の要素で絞った(ヘッダーは「含む」の形で出す)。
    pub list: bool,
}

/// navigation.filter-stack: 段として戻せる絞り込み(検索の語・同じ値の絞り込み・問題のある行だけ)。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Narrow {
    filter: Option<String>,
    same: Vec<Same>,
    only_problems: bool,
}

/// smartcase の一致(NV-1): 語に大文字があれば区別し、無ければ区別しない。空の語は一致しない。
pub(crate) fn matches(query: &str, text: &str) -> bool {
    if query.is_empty() {
        return false;
    }
    if query.chars().any(char::is_uppercase) {
        text.contains(query)
    } else {
        text.to_lowercase().contains(query)
    }
}

/// 検索の語がセルに一致するか(NV-1)。見せる文字か、部品(☑・札。SR-35)のセルなら値の文字で。
pub(crate) fn search_matches(app: &App, q: &str, row: &RowId, col: &str, text: &str) -> bool {
    matches(q, text) || matches(q, &app.plain(row, col))
}

impl App {
    /// セルの素の値(ためた値を重ねる。null とキーの無いセルは空。計算の列は値の文字)。
    /// 簡易の絞り込み(NV-2)と同じ値(NV-8)で比べる。
    pub(crate) fn plain(&self, row: &RowId, col: &str) -> String {
        if let Some(nv) = self.changes.pending(row, col) {
            return new_value_text(nv);
        }
        match self.cell(row, col) {
            Shown::Prop(c) => c.value.as_ref().map(value_plain).unwrap_or_default(),
            Shown::Computed(v) => val_text(&v),
            Shown::Unsupported(_) => String::new(),
        }
    }

    /// 簡易の絞り込み(NV-2)と同じ値の絞り込み(NV-8)を通るか。
    pub(crate) fn passes(&self, row: &RowId) -> bool {
        // condition.digit-stack・navigation.expr-filter・condition.view-settings(conds.rs)。
        if !self.cond_passes(row) {
            return false;
        }
        // NV-30: 問題のある行だけ(見えている列で)。
        if self.only_problems && !self.cols.iter().any(|c| self.problem(row, c).is_some()) {
            return false;
        }
        for s in &self.same {
            let hit = if s.by_keys {
                // NV-9: 頻度表の値(リストは要素ごと、空は値の無い行)。
                let key = (!s.value.is_empty()).then(|| s.value.clone());
                mdgrid::settings::value_keys(self.setting_value(row, &s.col).as_ref())
                    .contains(&key)
            } else {
                self.plain(row, &s.col) == s.value
            };
            if !hit {
                return false;
            }
        }
        match &self.filter {
            None => true,
            // tbd~navigation.value-labels-match の仮決め: 見せる名前(navigation.value-labels-cells)でも当たる。
            // navigation.search-scope: ノートの名前(全部の文字)と、ビューの列・隠した列・ビューに出していない
            // ノートのキーの値に当てる(見えている列だけだと、読みの列を出さないビューで名前の読みが当たらない)。
            Some(q) => {
                matches(q, &self.src.label(row))
                    || self.cols.iter().any(|c| {
                        matches(q, &self.plain(row, c))
                            || matches(q, &super::cell::shown_plain(self, row, c))
                    })
                    || self
                        .hidden
                        .iter()
                        .any(|(c, _, _)| matches(q, &self.plain(row, c)))
                    || self
                        .src
                        .columns()
                        .iter()
                        .filter(|c| !self.cols.contains(c))
                        .any(|c| matches(q, &self.plain(row, c)))
            }
        }
    }

    /// 検索の語に一致するか(見せている文字で。NV-1)。`col` が None ならノートの名前。
    pub(crate) fn search_hit(&self, row: &RowId, col: Option<&str>) -> bool {
        let Some(q) = &self.search else {
            return false;
        };
        match col {
            None => matches(q, &self.src.label(row)),
            Some(c) => search_matches(self, q, row, c, &shown(self, row, c).text),
        }
    }

    /// 表のモードの、移動・検索・選択の動作。扱ったら true。
    pub(crate) fn nav_action(&mut self, action: Action) -> bool {
        let last_row = self.slots.len().saturating_sub(1);
        // CV-8: 伸ばした行の高さで数える(0 では表の高さの半分)。
        let half = (super::rows::page(self) / 2).max(1);
        match action {
            Action::HalfPageDown => self.row = (self.row + half).min(last_row),
            Action::HalfPageUp => self.row = self.row.saturating_sub(half),
            Action::Search => self.open_prompt(Mode::Search),
            Action::QuickFilter => self.open_prompt(Mode::Filter),
            Action::SearchNext => self.search_step(true),
            Action::SearchPrev => self.search_step(false),
            Action::NextProblem => self.problem_step(true),
            Action::PrevProblem => self.problem_step(false),
            Action::ProblemsOnly => self.toggle_problems_only(),
            Action::Mark => {
                if let Some(r) = self.cur_row() {
                    if !self.marked.remove(&r) {
                        self.marked.insert(r);
                    }
                    self.row = (self.row + 1).min(last_row);
                }
            }
            Action::Visual => {
                if self.anchor.is_some() {
                    // 範囲を印にして決める。
                    let range = self.anchor_range_of(self.row);
                    self.anchor = None;
                    self.marked.extend(range);
                } else if let Some(r) = self.cur_row() {
                    self.anchor = Some(r);
                    self.message = Some(Msg::VisualHint.into());
                }
            }
            Action::ExtendUp | Action::ExtendDown => {
                if self.anchor.is_none() {
                    self.anchor = self.cur_row();
                }
                self.row = if action == Action::ExtendUp {
                    self.row.saturating_sub(1)
                } else {
                    (self.row + 1).min(last_row)
                };
            }
            Action::SelectAll => {
                self.marked.extend(self.rows.iter().cloned());
                self.anchor = None;
                self.message = Some(Msg::SelectedAll.fill(&[&self.rows.len()]));
            }
            Action::Escape => self.escape(),
            Action::HighlightSame => self.highlight_same(),
            Action::FilterSame => self.filter_same(),
            Action::FilterBack => self.filter_back(),
            _ => return false,
        }
        true
    }

    /// Esc(SR-18): 選択があれば選択を、無ければ簡易の絞り込み(と同じ値の絞り込み)を、それも無ければ数字のキーと
    /// 通知の欄から付けた名前の条件を(condition.esc-clear。いつも隠す条件 `hide` と、それを止めたものは変えない)、
    /// それも無ければ検索と同じ値の強調を解く。
    fn escape(&mut self) {
        if self.anchor.is_some() || !self.marked.is_empty() {
            self.anchor = None;
            self.marked.clear();
            self.message = Some(Msg::SelectionCleared.into());
        } else if self.filter.is_some() || !self.same.is_empty() || self.only_problems {
            self.filter = None;
            self.same.clear();
            self.only_problems = false;
            self.relayout();
            self.message = Some(Msg::FilterCleared.into());
        } else if !self.cond.on.is_empty() {
            self.cond.on.clear();
            self.relayout();
            self.message = Some(Msg::ConditionsCleared.into());
        } else if self.search.is_some() || self.same_mark.is_some() {
            self.search = None;
            self.same_mark = None;
        }
    }

    /// navigation.filter-stack: 今の絞り込みの段。
    pub(crate) fn narrow_now(&self) -> Narrow {
        Narrow {
            filter: self.filter.clone(),
            same: self.same.clone(),
            only_problems: self.only_problems,
        }
    }

    /// navigation.filter-stack: 前に数えたときから絞り込みが変わっていれば、前の絞り込みを戻す先に積む。
    /// 検索の欄で打っている途中は数えず、確定か取り消しで欄を閉じたときに1段にする。
    pub(crate) fn track_narrow(&mut self) {
        if self.mode == Mode::Filter {
            return;
        }
        let now = self.narrow_now();
        if now != self.narrow_settled {
            let before = std::mem::replace(&mut self.narrow_settled, now);
            self.narrow_back.push(before);
        }
    }

    /// `Ctrl+o`(navigation.filter-stack): 絞り込みを1段前に戻す。戻す段が無ければ知らせる。
    fn filter_back(&mut self) {
        let Some(before) = self.narrow_back.pop() else {
            self.message = Some(Msg::FilterBackNone.into());
            return;
        };
        self.filter = before.filter.clone();
        self.same = before.same.clone();
        self.only_problems = before.only_problems;
        self.narrow_settled = before;
        self.relayout();
        self.message = Some(Msg::FilterBackDone.fill(&[&self.narrow_back.len()]));
    }

    /// 絞り込み・並べ替えを変えたら、直した行を留めるのをやめて組み立て直す(NV-12)。
    pub(crate) fn relayout(&mut self) {
        self.stay.clear();
        self.regrid = true;
    }

    /// v の範囲(錨の行から `to` までのノートの行)。錨が表に無ければ空。
    fn anchor_range_of(&self, to: usize) -> Vec<RowId> {
        let Some((a, b)) = self.anchor_span(to) else {
            return Vec::new();
        };
        (a..=b)
            .filter_map(|i| match self.slots.get(i)? {
                Slot::Row(r) => self.rows.get(*r).cloned(),
                Slot::Head(_) | Slot::Gap => None,
            })
            .collect()
    }

    /// 錨の行と `to` の画面の行の範囲(小さい順)。
    pub(crate) fn anchor_span(&self, to: usize) -> Option<(usize, usize)> {
        let a = self.anchor.as_ref()?;
        let i = self.slots.iter().position(|s| match s {
            Slot::Row(r) => self.rows.get(*r) == Some(a),
            Slot::Head(_) | Slot::Gap => false,
        })?;
        Some((i.min(to), i.max(to)))
    }

    /// `--pick` で選び始める(OUT-3)。読むだけ(WB-15)は起動の側で当てる。表の Enter の案内を「選ぶ」にする。
    pub fn start_choosing(&mut self) {
        self.pick_out.choosing = true;
        for b in &mut self.keys {
            if b.mode == Mode::Table && b.action == Action::Edit {
                b.msg = mdgrid::i18n::Msg::KeyPickFinish;
                b.label = b.msg.ja();
                b.rank = 0;
            }
        }
    }

    /// `--pick` で選んだ行(表の並び)。取りやめたか、まだ選んでいなければ None。
    pub fn chosen(&self) -> Option<&[RowId]> {
        self.pick_out.chosen.as_deref()
    }

    /// `--pick` の表の動作(OUT-3)。Enter はノートの行なら印を付けた行(無ければ選んでいる行)を決めて終わる
    /// (見出しの行は開閉のまま)。Esc は印か範囲があれば解き(今どおり)、無ければ取りやめ。扱ったら true。
    pub(crate) fn choose_action(&mut self, action: Action) -> bool {
        match action {
            Action::Edit if self.cur_head().is_none() => {
                let mut rows = self.selection();
                if rows.is_empty() {
                    rows.extend(self.cur_row());
                }
                if rows.is_empty() {
                    self.message = Some(Msg::NoRowToSelect.into());
                } else {
                    self.pick_out.chosen = Some(rows);
                    self.quit = true;
                }
                true
            }
            // SR-18 の Esc の順(選択 → 絞り込み → 条件 → 検索・強調。condition.esc-clear)は保ち、解くものが何も
            // 無いときだけ取りやめ。
            Action::Escape
                if self.anchor.is_none()
                    && self.marked.is_empty()
                    && self.filter.is_none()
                    && self.same.is_empty()
                    && !self.only_problems
                    && self.cond.on.is_empty()
                    && self.search.is_none()
                    && self.same_mark.is_none() =>
            {
                self.quit = true;
                true
            }
            // WB-15: エディタはノートを書き換えられ、その画面が標準出力の結果に流れるので開かない。
            Action::OpenEditor => {
                self.message = Some(PICK_NO_EDITOR.into());
                true
            }
            _ => false,
        }
    }

    /// `--pick` のコピー(OUT-1)の OSC 52 を、画面と同じ端末(`/dev/tty`)へ送る(標準出力の結果に混ぜない)。
    pub fn copy_to_tty(&mut self) {
        self.clipboard = Box::new(super::external::TtyClipboard);
    }

    /// `--pick <列>` の列の名前を表の列の id にする(id か見出しで。隠した列も含む)。無ければ None。
    pub fn find_column(&self, name: &str) -> Option<String> {
        let all = || {
            self.cols
                .iter()
                .chain(self.hidden.iter().map(|(c, _, _)| c))
        };
        all()
            .find(|c| *c == name)
            .or_else(|| all().find(|c| self.title(c) == name))
            .cloned()
    }

    /// 表の列の名前(見せている列と隠した列。`--pick` の誤りの案内)。
    pub fn column_names(&self) -> Vec<String> {
        self.cols
            .iter()
            .chain(self.hidden.iter().map(|(c, _, _)| c))
            .map(|c| self.title(c))
            .collect()
    }

    /// `--pick <列>` の1行(OUT-3): `--print` と同じ素の文字(印なし・リストは `, `・日付は YYYY-MM-DD)で、
    /// 改行は空白。ためた値があれば重ねる。
    pub fn pick_text(&self, row: &RowId, col: &str) -> String {
        let cell = match self.cell(row, col) {
            Shown::Prop(c) => PrintCell::Prop(match self.changes.pending(row, col) {
                Some(nv) => Some(value_of(nv)),
                None => c.value,
            }),
            Shown::Computed(v) => PrintCell::Computed(v),
            Shown::Unsupported(_) => PrintCell::Unsupported,
        };
        print::one_line(&print::plain(&cell))
    }

    /// 選んだ行(印と v の範囲。表の並びで。NV-5)。
    pub(crate) fn selection(&self) -> Vec<RowId> {
        let range: HashSet<RowId> = self.anchor_range_of(self.row).into_iter().collect();
        if self.marked.is_empty() && range.is_empty() {
            return Vec::new();
        }
        self.rows
            .iter()
            .filter(|r| self.marked.contains(*r) || range.contains(*r))
            .cloned()
            .collect()
    }

    /// `*`: 選んだセルと同じ値の行を強調する(NV-8)。同じセルでもう一度押すと解く。
    fn highlight_same(&mut self) {
        let Some((row, col)) = self.selected() else {
            self.message = Some(Msg::SelectValueCell.into());
            return;
        };
        let v = self.plain(&row, &col);
        if self.same_mark.as_ref() == Some(&(col.clone(), v.clone())) {
            self.same_mark = None;
            return;
        }
        let n = self
            .rows
            .iter()
            .filter(|r| self.plain(r, &col) == v)
            .count();
        self.message = Some(Msg::HighlightSame.fill(&[&self.title(&col), &shown_value(&v), &n]));
        self.same_mark = Some((col, v));
    }

    /// `,`: 選んだセルと同じ値の行だけに絞る(NV-8)。同じ条件でもう一度押すと解く。
    fn filter_same(&mut self) {
        let Some((row, col)) = self.selected() else {
            self.message = Some(Msg::SelectValueCell.into());
            return;
        };
        let v = self.plain(&row, &col);
        let label = format!("{} = {}", self.title(&col), shown_value(&v));
        if matches!(self.same.as_slice(), [s] if s.col == col && s.value == v) {
            self.same.clear();
            self.message = Some(Msg::SameFilterCleared.fill(&[&label]));
        } else {
            self.same = vec![Same {
                col,
                value: v,
                by_keys: false,
                list: false,
            }];
            self.message = Some(Msg::SameFilterOn.fill(&[&label]));
        }
        self.relayout();
    }

    /// `/`・`\`: 下の行の入力を開く。
    fn open_prompt(&mut self, mode: Mode) {
        let text = match mode {
            Mode::Filter => self.filter.clone().unwrap_or_default(),
            _ => String::new(),
        };
        self.prompt = Some(Prompt {
            text,
            origin: (self.row, self.col, self.top, self.search.clone()),
        });
        self.set_mode(mode);
    }

    /// 入力に文字を足す(打つたびに検索・絞り込みを当てる)。
    pub(crate) fn prompt_insert(&mut self, c: char) {
        self.message = None;
        if let Some(p) = &mut self.prompt {
            p.text.push(c);
        }
        self.prompt_changed();
        self.refresh_if_needed();
    }

    pub(crate) fn prompt_changed(&mut self) {
        let Some(p) = &self.prompt else {
            return;
        };
        let text = p.text.clone();
        let (row, col, top, _) = p.origin.clone();
        if self.mode == Mode::Search {
            self.search = (!text.is_empty()).then_some(text);
            self.row = row;
            self.col = col;
            self.top = top;
            self.search_at = None;
            if self.search.is_some() && !self.search_from(true, true) {
                self.message = Some(Msg::NotFound.into());
            }
        } else {
            self.filter = (!text.is_empty()).then_some(text);
            self.relayout();
        }
    }

    /// 検索・絞り込みの入力の動作。
    pub(crate) fn prompt_action(&mut self, action: Action) {
        match action {
            Action::Commit => {
                // NV-1: 一致の無い語で確定しても「見つからない」を残す(表へ戻るとメッセージが消えるため)。
                let missed = (self.mode == Mode::Search && self.search_at.is_none())
                    .then(|| self.search.clone())
                    .flatten();
                self.prompt = None;
                self.set_mode(Mode::Table);
                if let Some(term) = missed {
                    self.message = Some(Msg::NotFoundTerm.fill(&[&term]));
                }
            }
            Action::Cancel => {
                let p = self.prompt.take();
                if self.mode == Mode::Search {
                    // 取り消し: 開く前の選択と語に戻る。
                    if let Some(p) = p {
                        let (row, col, top, before) = p.origin;
                        self.row = row;
                        self.col = col;
                        self.top = top;
                        self.search = before;
                    }
                } else {
                    // NV-2: Esc で簡易の絞り込みを解く。
                    self.filter = None;
                    self.relayout();
                }
                self.set_mode(Mode::Table);
            }
            Action::DeleteBack => {
                if let Some(p) = &mut self.prompt {
                    p.text.pop();
                }
                self.prompt_changed();
            }
            _ => {}
        }
    }

    /// `n` `N`: 次・前の一致へ(端で回る。NV-1)。
    /// NV-30: 次・前の問題(CV-9)のセルへ跳ぶ。行の順、同じ行では列の順に探し、端で反対の端に回る。
    /// 跳んだらメッセージ行に理由。問題が無ければ知らせて動かない。
    fn problem_step(&mut self, forward: bool) {
        let n = self.slots.len();
        let m = self.cols.len();
        let total = n * m;
        if total == 0 {
            self.message = Some(Msg::NoProblems.into());
            return;
        }
        let start = self.row * m + self.col.min(m - 1);
        for step in 1..=total {
            let p = if forward {
                (start + step) % total
            } else {
                (start + total * 2 - step) % total
            };
            let (i, j) = (p / m, p % m);
            let Some(Slot::Row(r)) = self.slots.get(i) else {
                continue;
            };
            let Some(row) = self.rows.get(*r) else {
                continue;
            };
            if let Some(reason) = self.problem(row, &self.cols[j]) {
                self.row = i;
                self.col = j;
                self.scroll_into_view();
                let title = self.title(&self.cols[j]);
                self.message = Some(Msg::ProblemAt.fill(&[&title, &reason.text()]));
                return;
            }
        }
        self.message = Some(Msg::NoProblems.into());
    }

    /// NV-30: 問題のある行だけに絞る・外す。
    fn toggle_problems_only(&mut self) {
        self.only_problems = !self.only_problems;
        self.message = Some(if self.only_problems {
            Msg::ProblemsOnlyOn.into()
        } else {
            Msg::ProblemsOnlyOff.into()
        });
        self.relayout();
    }

    fn search_step(&mut self, forward: bool) {
        if self.search.is_none() {
            self.message = Some(Msg::NoSearchTerm.into());
            return;
        }
        if !self.search_from(forward, false) {
            self.message =
                Some(Msg::NotFoundTerm.fill(&[&self.search.clone().unwrap_or_default()]));
        }
    }

    /// 今の位置から一致を探して移る。`inclusive` なら今の位置も含める。見つかれば true。
    /// 位置は (画面の行, k)。k = 0 はノートの名前、k = j + 1 は列 j。
    fn search_from(&mut self, forward: bool, inclusive: bool) -> bool {
        let n = self.slots.len();
        let m = self.cols.len() + 1;
        if n == 0 {
            return false;
        }
        let here = match self.search_at {
            Some((i, k)) if i == self.row => k,
            _ => self.col + 1,
        };
        let total = n * m;
        let start = self.row * m + here;
        let first = usize::from(!inclusive);
        for step in first..=total {
            let p = if forward {
                (start + step) % total
            } else {
                (start + total * 2 - step) % total
            };
            let (i, k) = (p / m, p % m);
            let Some(Slot::Row(r)) = self.slots.get(i) else {
                continue;
            };
            let Some(row) = self.rows.get(*r) else {
                continue;
            };
            let col = (k > 0).then(|| self.cols[k - 1].as_str());
            if self.search_hit(row, col) {
                self.row = i;
                if k > 0 {
                    self.col = k - 1;
                }
                self.search_at = Some((i, k));
                if forward && p < start && !inclusive {
                    self.message = Some(Msg::WrappedToTop.into());
                } else if !forward && p > start {
                    self.message = Some(Msg::WrappedToBottom.into());
                }
                return true;
            }
        }
        false
    }
}

/// 同じ値の知らせの値(空は `(空)`)。
pub(crate) fn shown_value(v: &str) -> String {
    if v.is_empty() {
        Msg::EmptyHeading.into()
    } else {
        v.to_string()
    }
}

/// `--pick`(OUT-3)の状態。
#[derive(Default)]
pub(crate) struct PickOut {
    /// 選んでいる。Enter で `chosen` を決めて終わり、q と(印も範囲も無いときの)Esc で取りやめる。
    pub choosing: bool,
    /// 選んだ行(表の並び)。None のまま終われば取りやめ。
    pub chosen: Option<Vec<RowId>>,
}
