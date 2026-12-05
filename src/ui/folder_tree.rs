//! 木の画面(specs/_history/decidespec/tree/spec.md の TR-1〜TR-7。`impl App` の続き): 階層を文字の列で持つ表を、左のフォルダの木と、
//! 右の選んだフォルダの直下の行で見せる。表の画面とは別の画面の型(SC-9)で、画面の型のメニュー(REL-8)と
//! キー `T` で切り替える。木を組むのは画面に依存しない `mdgrid::folder_tree`。
//!
//! 木は開いたときの表の行(今のビューを通った行。TR-1)で組み、外で変わったら組み直す(開閉と選びは鍵で保つ)。
//! 段組み(TR-6): 描ける幅 76 以上は左右に並べ、未満は1つずつにして上のタブの行と Tab で切り替える。窓は関係マップと
//! 同じ枠と題(relmap.rs の `panel`)。右の欄の行の操作(URL を開く・表でこの行を見る)は `x` の小さな窓(TR-5)。

use super::app::App;
use super::keymap::{Action, Mode};
use super::popup;
use super::relmap::{panel, side_by_side};
use super::width::{fit, sanitize, width, Align};
use mdgrid::base::Shown;
use mdgrid::folder_tree::{self, Entry, Tree, TreeSpec};
use mdgrid::i18n::Msg;
use mdgrid::source::{RowId, Value};
use mdgrid::types::Kind;
use mdgrid::writeback::NewValue;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use std::collections::HashSet;

/// 選んでいる欄。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    Folders,
    Rows,
}

/// 木の画面の状態(開いている間だけ)。
pub(crate) struct FolderTree {
    pub tree: Tree,
    /// 木に入れた行(`Folder::rows` の添字の先)。
    pub rows: Vec<RowId>,
    /// 閉じたフォルダの鍵。
    pub folded: HashSet<String>,
    /// 選んだフォルダ(`tree.folders` の添字)。
    pub sel: usize,
    /// 右の欄で選んだ行(選んだフォルダの直下の行の並びの添字)。
    pub item: usize,
    pub focus: Pane,
    /// 行の操作の窓(TR-5)で選んでいる項目。開いていなければ None。
    pub menu: Option<usize>,
    /// tree.move-row-pick: 別のフォルダへ移している行(左の欄で移す先を選んでいる間)。
    pub moving: Option<RowId>,
    /// 組み直したあとに選ぶ行(移した・並べ替えた行。tree.move-row-pick・tree.reorder-move)。
    pub follow: Option<RowId>,
}

impl FolderTree {
    /// 見せるフォルダ(開いているものだけ、前順)。
    pub(crate) fn shown(&self) -> Vec<usize> {
        self.tree.shown(&self.folded)
    }

    /// 選んだフォルダの直下の行(`rows` の添字。order の並び)。
    fn items(&self) -> &[usize] {
        self.tree
            .folders
            .get(self.sel)
            .map_or(&[][..], |f| f.rows.as_slice())
    }

    /// 右の欄で選んでいる行。
    pub(crate) fn row(&self) -> Option<&RowId> {
        self.items().get(self.item).map(|&i| &self.rows[i])
    }

    /// 選んだフォルダの道(根から、`sep` でつなぐ)。
    fn path_of(&self, f: usize, sep: &str) -> String {
        let mut parts = Vec::new();
        let mut up = Some(f);
        while let Some(k) = up {
            parts.push(self.tree.folders[k].name.clone());
            up = self.tree.folders[k].parent;
        }
        parts.reverse();
        parts.join(sep)
    }
}

/// 段組みの寸法(描画とクリックで同じものを使う)。窓の (左の桁, 幅)。体の行は上から。
struct Geo {
    /// 左右に並べるか(狭ければ1つずつ)。
    two: bool,
    left: (usize, usize),
    right: (usize, usize),
    /// 1つずつのときのタブの行の数(0 か 1)。
    tabs: usize,
    /// 窓の高さ。
    ph: usize,
}

/// 幅 `w`・体の高さ `h` の段組み(TR-6)。
fn geo(w: usize, h: usize) -> Geo {
    // 80 桁の端末(描ける幅 79)でも並べる。
    if w >= 76 {
        let lw = (w * 2 / 5).clamp(20, 44);
        Geo {
            two: true,
            left: (0, lw),
            right: (lw, w - lw),
            tabs: 0,
            ph: h,
        }
    } else {
        Geo {
            two: false,
            left: (0, w),
            right: (0, w),
            tabs: 1,
            ph: h.saturating_sub(1),
        }
    }
}

/// 見せる行の数 `vis` の窓で、`pos` 番目が見えるようにするずらし。
fn scroll(pos: usize, vis: usize) -> usize {
    (pos + 1).saturating_sub(vis.max(1))
}

/// 体の始まりの画面の行(ヘッダーの上の余白・ヘッダー・帯の上の余白の下)。
fn body_y(app: &App) -> usize {
    super::bands::top_rows(app) + 1 + super::bands::bar_padding(app)
}

/// 体の高さ(下の帯とメッセージ行を除く)。`h` は描ける行の数。
fn body_h(app: &App, h: usize) -> usize {
    h.saturating_sub(body_y(app) + 2)
}

/// 行の操作の窓の項目(TR-5)。
fn menu_items(app: &App, ft: &FolderTree) -> Vec<(Action, &'static str)> {
    let Some(row) = ft.row() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if app.row_url(row).is_some() {
        out.push((Action::OpenUrl, Msg::KeyOpenUrl.text()));
    }
    out.push((Action::Run, Msg::TreeShowInTable.text()));
    out
}

/// 行の操作の窓の置き場所: (桁, 上の縁の行, 幅, 中の行の数)。
fn menu_geom(app: &App, ft: &FolderTree) -> Option<(usize, usize, usize, usize)> {
    ft.menu?;
    let items = menu_items(app, ft);
    let (w, limit) = popup::screen(app);
    let inner = items
        .iter()
        .map(|(_, l)| width(l) + 2)
        .chain([width(Msg::KeyTreeMenu.text())])
        .max()
        .unwrap_or(10)
        + 1;
    let iw = (inner + 2).min(w);
    let g = geo(w, body_h(app, limit + 2));
    let x = (g.right.0 + 2).min(w.saturating_sub(iw));
    let top = body_y(app) + g.tabs + 2;
    (top + items.len() + popup::FRAME <= limit).then_some((x, top, iw, items.len()))
}

impl App {
    /// TR-1・TR-2: この表で木を出せるか(印に木の設定があり、階層の列が表にある)。読み込みの途中は列を待たない。
    pub(crate) fn tree_ready(&self) -> bool {
        match &self.tree_spec {
            Some((spec, _)) => !self.columns_settled() || self.tree_column_ok(spec),
            None => false,
        }
    }

    /// 階層の列が表にあるか(ノートのキーの列か、計算の列・ファイルの列)。
    fn tree_column_ok(&self, spec: &TreeSpec) -> bool {
        spec.path.starts_with("formula.")
            || spec.path.starts_with("file.")
            || self.has_column(&spec.path)
    }

    /// TR-2: 読み終えたときに、階層の列が表に無ければ CLI-3 の形で警告し、木を出さない。
    pub(crate) fn check_tree_column(&mut self) {
        let Some((spec, at)) = self.tree_spec.clone() else {
            return;
        };
        if self.tree_column_ok(&spec) {
            return;
        }
        let w = Msg::SettingWarn.fill(&[
            &format!(
                "{}/{}",
                mdgrid::workspace::MARKER_DIR,
                mdgrid::workspace::MARKER_FILE
            ),
            &format!("{at}.path"),
            &Msg::RsnTreeNoColumn.fill(&[&spec.path]),
        ]);
        self.message = Some(match self.message.take() {
            Some(m) => format!("{m} / {w}"),
            None => w,
        });
    }

    /// 階層の値(リストなら最初の要素。前提の「版1 は最初の要素だけ」)。
    fn tree_text(&self, row: &RowId, col: &str) -> String {
        if self.changes.pending(row, col).is_none() {
            if let Shown::Prop(c) = self.cell(row, col) {
                if let Some(Value::List(items)) = &c.value {
                    return items
                        .first()
                        .map(mdgrid::print::value_plain)
                        .unwrap_or_default();
                }
            }
        }
        self.plain(row, col)
    }

    /// 今のビューを通った行で木を組む。
    fn build_tree(&self, spec: &TreeSpec) -> (Tree, Vec<RowId>) {
        let rows = self.rows.clone();
        let entries: Vec<Entry> = rows
            .iter()
            .map(|r| Entry {
                path: folder_tree::split(&self.tree_text(r, &spec.path), &spec.separator),
                order: spec
                    .order
                    .as_ref()
                    .map(|o| self.plain(r, o))
                    .unwrap_or_default(),
                name: self.src.label(r),
            })
            .collect();
        (folder_tree::build(&entries, Msg::TreeNone.text()), rows)
    }

    /// TR-1: 木の画面を開く。今の表の行があれば、そのフォルダとその行を選ぶ。
    pub(crate) fn open_tree(&mut self) {
        let Some((spec, _)) = self.tree_spec.clone().filter(|_| self.tree_ready()) else {
            // 設定はあって階層の列が表に無いなら、その列を言う(「設定が無い」と言わない)。
            self.message = Some(match &self.tree_spec {
                Some((s, _)) => Msg::RsnTreeNoColumn.fill(&[&s.path]),
                None => Msg::TreeNotSet.text().into(),
            });
            return;
        };
        let (tree, rows) = self.build_tree(&spec);
        if tree.folders.is_empty() {
            self.message = Some(Msg::TreeNoRows.text().into());
            return;
        }
        let mut ft = FolderTree {
            tree,
            rows,
            folded: HashSet::new(),
            sel: 0,
            item: 0,
            focus: Pane::Folders,
            menu: None,
            moving: None,
            follow: None,
        };
        ft.sel = ft.tree.roots.first().copied().unwrap_or(0);
        if let Some(cur) = self.cur_row() {
            select_row(&mut ft, &cur);
        }
        self.leave_screens();
        self.folder_tree = Some(ft);
        self.set_mode(Mode::Tree);
    }

    /// 外で変わったら組み直す(開閉・選んだフォルダと行は鍵で保つ)。
    pub(crate) fn rebuild_tree(&mut self) {
        let Some(old) = self.folder_tree.as_ref() else {
            return;
        };
        let Some((spec, _)) = self.tree_spec.clone() else {
            return;
        };
        let key = old.tree.folders.get(old.sel).map(|f| f.key.clone());
        let row = old.follow.clone().or_else(|| old.row().cloned());
        let (folded, focus, moving) = (old.folded.clone(), old.focus, old.moving.clone());
        let (tree, rows) = self.build_tree(&spec);
        let mut ft = FolderTree {
            tree,
            rows,
            folded,
            sel: 0,
            item: 0,
            focus,
            menu: None,
            moving,
            follow: None,
        };
        ft.sel = key
            .and_then(|k| ft.tree.find(&k))
            .or_else(|| ft.tree.roots.first().copied())
            .unwrap_or(0);
        if let Some(r) = row {
            if let Some(i) = ft.items().iter().position(|&i| ft.rows[i] == r) {
                ft.item = i;
            }
        }
        self.folder_tree = Some(ft);
    }

    /// 木の画面を閉じて表の画面に戻る。
    pub(crate) fn close_tree(&mut self) {
        self.folder_tree = None;
        self.set_mode(Mode::Table);
    }

    /// TR-4: 右の欄で選んだ行を、表の画面で選ぶ。
    fn tree_show_in_table(&mut self) {
        let Some(row) = self.folder_tree.as_ref().and_then(|f| f.row().cloned()) else {
            return;
        };
        self.close_tree();
        if !self.select_row_id(&row) {
            self.message = Some(Msg::TreeRowHidden.text().into());
        }
    }

    /// 表の行(RowId)を選ぶ。見えなければ偽。
    fn select_row_id(&mut self, id: &RowId) -> bool {
        let at = self.rows.iter().position(|r| r == id).and_then(|r| {
            self.slots
                .iter()
                .position(|s| *s == super::grid::Slot::Row(r))
        });
        match at {
            Some(i) => {
                self.row = i;
                self.scroll_into_view();
                true
            }
            None => false,
        }
    }

    /// TR-5: 行の開いてよい URL(今のビューの列の順に見て、無ければ表の列の順)。
    pub(crate) fn row_url(&self, row: &RowId) -> Option<String> {
        let mut cols: Vec<String> = self.cols.clone();
        for c in self.src.columns() {
            if !cols.contains(&c) {
                cols.push(c);
            }
        }
        cols.iter()
            .find_map(|c| folder_tree::web_url(&self.plain(row, c)).map(str::to_string))
    }

    /// TR-5: 行の URL を開く。開く前に下の帯(メッセージ行)に URL を出す。http・https 以外は開かない。
    pub(crate) fn open_row_url(&mut self, row: &RowId) {
        let Some(url) = self.row_url(row) else {
            self.message = Some(Msg::TreeNoUrl.text().into());
            return;
        };
        self.open_url(&url);
    }

    /// TR-5: `url`(`folder_tree::web_url` を通った値)を開く口に渡す。開く前にメッセージ行に URL を出す。
    /// `O`・`o`・パレット・操作の一覧と、選んでいる URL のクリック(screen.url-click-open・tree.url-click-open・
    /// navigation.detail-url-open)が通る1つの道。
    pub(crate) fn open_url(&mut self, url: &str) {
        // tree.open-url-disguised: 実行ファイルを指す URL と、向きを変える文字を含む URL は開かない。
        if let Some(r) = folder_tree::url_refusal(url) {
            self.message = Some(match r {
                folder_tree::UrlRefusal::Executable(ext) => {
                    Msg::UrlRefuseExecutable.fill(&[&sanitize(url), &ext])
                }
                folder_tree::UrlRefusal::Bidi => Msg::UrlRefuseBidi.fill(&[&sanitize(url)]),
            });
            return;
        }
        self.message = Some(Msg::UrlOpening.fill(&[&sanitize(url)]));
        if let Err(e) = self.opener.open(url) {
            self.message = Some(Msg::UrlOpenFailed.fill(&[&sanitize(url), &e]));
        }
    }

    /// screen.url-click-open: 行 `row` の列 `col` の値の全体が http・https の URL なら、その URL(開くかどうかは
    /// 開くときに `url_refusal` で決める)。
    pub(crate) fn value_url(&self, row: &RowId, col: &str) -> Option<String> {
        folder_tree::web_url(&self.plain(row, col)).map(str::to_string)
    }

    /// TR-5: 表の画面の `open_url`(`O`・パレット・操作の一覧): 今の行の URL を開く。
    /// screen.open-url-cell-first: 選んでいるセルの値が URL なら、行のほかの列の URL より先にそのセルの URL。
    pub(crate) fn open_url_here(&mut self) {
        if let Some(url) = self
            .selected()
            .and_then(|(row, col)| self.value_url(&row, &col))
        {
            return self.open_url(&url);
        }
        match self.cur_row() {
            Some(r) => self.open_row_url(&r),
            None => self.message = Some(Msg::TreeNoUrl.text().into()),
        }
    }

    /// 木の画面の動作。
    pub(crate) fn tree_action(&mut self, action: Action) {
        let Some(mut ft) = self.folder_tree.take() else {
            return self.set_mode(Mode::Table);
        };
        // TR-5: 行の操作の窓が開いていれば、窓の動作。
        if let Some(sel) = ft.menu {
            let items = menu_items(self, &ft);
            match action {
                Action::Up | Action::Down => {
                    ft.menu = popup::step_sel(sel, items.len(), action, 0);
                    self.folder_tree = Some(ft);
                }
                Action::Run => {
                    ft.menu = None;
                    self.folder_tree = Some(ft);
                    if let Some((a, _)) = items.get(sel) {
                        self.tree_action(*a);
                    }
                }
                _ => {
                    ft.menu = None;
                    self.folder_tree = Some(ft);
                }
            }
            return;
        }
        // tree.move-row-pick: 移す先を選んでいる間は、左の欄でフォルダを選ぶ。Enter で移し、Esc・q・m でやめる。
        if ft.moving.is_some() {
            match action {
                Action::Run => {
                    self.folder_tree = Some(ft);
                    return self.tree_move_here();
                }
                Action::Close | Action::TreeMoveRow => {
                    ft.moving = None;
                    self.folder_tree = Some(ft);
                    self.message = Some(Msg::TreeMoveCancelled.text().into());
                    return;
                }
                Action::Help => {
                    self.folder_tree = Some(ft);
                    return self.open_help();
                }
                Action::Up | Action::Down | Action::Left | Action::Right | Action::Toggle => {
                    ft.focus = Pane::Folders;
                }
                // ほかの動作はしない(移す先を選び終えるか、やめるまで)。
                _ => {
                    self.folder_tree = Some(ft);
                    return self.tree_move_prompt();
                }
            }
        }
        let shown = ft.shown();
        let pos = shown.iter().position(|&f| f == ft.sel).unwrap_or(0);
        let n_items = ft.items().len();
        let has_kids = !ft.tree.folders[ft.sel].kids.is_empty();
        let key = ft.tree.folders[ft.sel].key.clone();
        let folded = ft.folded.contains(&key);
        match (action, ft.focus) {
            (Action::Up | Action::Down, Pane::Folders) => {
                let next = if action == Action::Up {
                    pos.saturating_sub(1)
                } else {
                    (pos + 1).min(shown.len().saturating_sub(1))
                };
                if let Some(&f) = shown.get(next) {
                    if f != ft.sel {
                        ft.sel = f;
                        ft.item = 0;
                    }
                }
            }
            (Action::Up | Action::Down, Pane::Rows) => {
                ft.item = if action == Action::Up {
                    ft.item.saturating_sub(1)
                } else {
                    (ft.item + 1).min(n_items.saturating_sub(1))
                };
            }
            (Action::Run, Pane::Folders) if !has_kids => {
                if n_items > 0 {
                    ft.focus = Pane::Rows;
                }
            }
            (Action::Toggle, _) | (Action::Run, Pane::Folders) => toggle(&mut ft, &key, has_kids),
            // tree.move-row-pick: 移す先を選んでいる間は、右の欄へ移らない。
            (Action::Right, Pane::Folders) if ft.moving.is_some() => {
                if has_kids && folded {
                    ft.folded.remove(&key);
                }
            }
            (Action::Right, Pane::Folders) => {
                if has_kids && folded {
                    ft.folded.remove(&key);
                } else if n_items > 0 {
                    ft.focus = Pane::Rows;
                }
            }
            (Action::Left, Pane::Folders) => {
                if has_kids && !folded {
                    ft.folded.insert(key);
                } else if let Some(p) = ft.tree.folders[ft.sel].parent {
                    ft.sel = p;
                    ft.item = 0;
                }
            }
            (Action::Left, Pane::Rows) => ft.focus = Pane::Folders,
            (Action::Right, Pane::Rows) => {}
            (Action::NextSection | Action::PrevSection, _) => {
                ft.focus = match ft.focus {
                    Pane::Folders => Pane::Rows,
                    Pane::Rows => Pane::Folders,
                };
            }
            (Action::Run, Pane::Rows) => {
                self.folder_tree = Some(ft);
                return self.tree_show_in_table();
            }
            (Action::OpenUrl, _) => {
                let row = ft.row().cloned();
                self.folder_tree = Some(ft);
                match row {
                    Some(r) => self.open_row_url(&r),
                    None => self.message = Some(Msg::TreeNoUrl.text().into()),
                }
                return;
            }
            (Action::Menu, _) => {
                if ft.row().is_some() {
                    ft.menu = Some(0);
                    self.folder_tree = Some(ft);
                    if menu_geom(self, self.folder_tree.as_ref().expect("tree")).is_none() {
                        self.folder_tree.as_mut().expect("tree").menu = None;
                        self.message = Some(Msg::MenuNoRoom.text().into());
                    }
                    return;
                }
            }
            (Action::Close | Action::TreeView, _) => return self.close_tree(),
            // tree.move-row-pick: 右の欄の行を別のフォルダへ移す(左の欄で移す先を選ぶ)。
            (Action::TreeMoveRow, _) => {
                self.folder_tree = Some(ft);
                return self.tree_move_start();
            }
            // tree.reorder-move: 右の欄の行を上下に動かす。
            (Action::MoveItemUp | Action::MoveItemDown, _) => {
                self.folder_tree = Some(ft);
                return self.tree_reorder(action == Action::MoveItemUp);
            }
            (Action::Undo | Action::Redo, _) => {
                self.folder_tree = Some(ft);
                return self.kanban_undo(action == Action::Redo);
            }
            // tree.move-row-pending: 保存は表の保存の確かめ(差分)を通る。
            (Action::Save, _) => {
                self.folder_tree = Some(ft);
                self.close_tree();
                return self.apply(Action::Save);
            }
            (Action::Help, _) => {
                self.folder_tree = Some(ft);
                return self.open_help();
            }
            (Action::Palette, _) => {
                self.folder_tree = Some(ft);
                return self.open_palette();
            }
            // パレットから選んだ木に無い動作は、表の画面に戻ってからする。右の欄で選んでいる行を表で選べれば
            // そこで。選べなければ、行やセルに効く動作だけしない(表の別の行に効かせない。ガント・カンバンと同じ)。
            (a, _) => {
                let row = ft.row().cloned();
                self.folder_tree = Some(ft);
                return self.act_from_screen(row, a, Msg::TreeEmptyFolder);
            }
        }
        let moving = ft.moving.is_some();
        self.folder_tree = Some(ft);
        if moving {
            self.tree_move_prompt();
        }
    }

    /// tree.move-row-pick: 移す先を選ぶ案内(メッセージ行。動作のたびに出し直す)。
    fn tree_move_prompt(&mut self) {
        let Some(row) = self.folder_tree.as_ref().and_then(|f| f.moving.clone()) else {
            return;
        };
        let name = row_name(self, &row);
        self.message = Some(Msg::TreeMovePick.fill(&[&name]));
    }

    /// tree.move-row-pick: 右の欄で選んでいる行を移し始める(左の欄で移す先を選ぶ)。
    fn tree_move_start(&mut self) {
        let Some(row) = self.folder_tree.as_ref().and_then(|f| f.row().cloned()) else {
            self.message = Some(Msg::TreeEmptyFolder.text().into());
            return;
        };
        // WB-15: 読むだけで開いたら書かない(移す先を選ぶ前に断る)。
        if self.readonly {
            self.message = Some(super::startup::READONLY.into());
            return;
        }
        if let Some(ft) = self.folder_tree.as_mut() {
            ft.moving = Some(row);
            ft.focus = Pane::Folders;
        }
        self.tree_move_prompt();
    }

    /// tree.move-row-pick・tree.move-row-pending: 移している行を、左の欄で選んだフォルダへ移す。その行の階層の列の値を
    /// 選んだフォルダの階層の文字(根から区切りでつないだもの)に書き換える変更としてためる(保存で差分を見せてから書く)。
    fn tree_move_here(&mut self) {
        let Some((spec, _)) = self.tree_spec.clone() else {
            return;
        };
        let Some(ft) = self.folder_tree.as_mut() else {
            return;
        };
        let Some(row) = ft.moving.take() else {
            return;
        };
        let Some(target) = ft.tree.folders.get(ft.sel) else {
            return;
        };
        // 外で変わって木から消えた行は移さない。
        let Some(at) = ft.rows.iter().position(|r| *r == row) else {
            self.message = Some(Msg::TreeEmptyFolder.text().into());
            return;
        };
        if target.rows.contains(&at) {
            self.message = Some(Msg::TreeMoveSame.text().into());
            return;
        }
        // tbd~tree.move-to-none: 「(なし)」へは移さない(階層の列を空にするのは表で)。
        if target.none {
            self.message = Some(Msg::TreeMoveToNone.text().into());
            return;
        }
        let to = ft.path_of(ft.sel, &spec.separator);
        let key = target.key.clone();
        if let Err(m) = self.tree_write(&[(row.clone(), spec.path.clone(), to.clone())]) {
            self.message = Some(m);
            return;
        }
        // 移した先のフォルダで、移した行を選ぶ(組み直しで)。
        if let Some(ft) = self.folder_tree.as_mut() {
            ft.follow = Some(row.clone());
            ft.focus = Pane::Rows;
            if let Some(f) = ft.tree.find(&key) {
                ft.sel = f;
            }
        }
        let name = row_name(self, &row);
        self.message = Some(Msg::TreeMoved.fill(&[&name, &sanitize(&to)]));
    }

    /// tree.reorder-move・tree.reorder-renumber: 右の欄で選んでいる行を上(`up`)か下へ1つ動かし、そのフォルダの直下の
    /// 行の order の列を、新しい並びどおりに 10・20・30…に振り直す変更としてためる(値の変わる行だけ)。
    fn tree_reorder(&mut self, up: bool) {
        let Some((spec, _)) = self.tree_spec.clone() else {
            return;
        };
        let Some(ft) = self.folder_tree.as_ref() else {
            return;
        };
        let Some(row) = ft.row().cloned() else {
            self.message = Some(Msg::TreeEmptyFolder.text().into());
            return;
        };
        let Some(order) = spec.order.clone() else {
            self.message = Some(Msg::TreeNoOrder.text().into());
            return;
        };
        let mut list: Vec<RowId> = ft.items().iter().map(|&i| ft.rows[i].clone()).collect();
        let k = ft.item;
        let to = if up {
            k.checked_sub(1)
        } else {
            (k + 1 < list.len()).then_some(k + 1)
        };
        let Some(to) = to else {
            self.message = Some(Msg::TreeReorderEdge.text().into());
            return;
        };
        list.swap(k, to);
        let cells: Vec<(RowId, String, String)> = list
            .iter()
            .enumerate()
            .map(|(i, r)| (r.clone(), order.clone(), ((i + 1) * 10).to_string()))
            .filter(|(r, c, v)| self.plain(r, c).trim() != v)
            .collect();
        if let Err(m) = self.tree_write(&cells) {
            self.message = Some(m);
            return;
        }
        if let Some(ft) = self.folder_tree.as_mut() {
            ft.follow = Some(row.clone());
        }
        let name = row_name(self, &row);
        self.message = Some(Msg::TreeReordered.fill(&[&name, &sanitize(&order)]));
    }

    /// 木の画面から書く値(行・列・文字)を、確かめてから1手でためる(片方だけ書かない。取り消しも1手)。
    /// 読むだけ・読むだけのセル・キーの名前の変更か削除をためた列・リストの列・型に合わない値は理由を返す。
    fn tree_write(&mut self, cells: &[(RowId, String, String)]) -> Result<(), String> {
        // WB-15: 読むだけで開いたら書かない。
        if self.readonly {
            return Err(super::startup::READONLY.into());
        }
        let mut items = Vec::new();
        for (r, col, text) in cells {
            // 読むだけのセル(計算の列・ファイルの列など。BV-7・BV-12)は理由を出す。
            self.editable(r, col)?;
            // CE-29: キーの名前の変更か削除をためた列は、値の書き換えで黙って上書きしない。
            if matches!(
                self.changes.pending(r, col),
                Some(NewValue::RenameKey(_) | NewValue::DeleteKey)
            ) {
                return Err(Msg::KanbanKeyPending.fill(&[&sanitize(col)]));
            }
            // リストの列(版1 は最初の要素だけを階層に読む)には、文字で書いて要素を消さない。
            if self.col_type(col) == Kind::List {
                return Err(Msg::TreeListColumn.fill(&[&sanitize(col)]));
            }
            items.push((
                r.clone(),
                col.clone(),
                super::kanban::value_for(self, col, text)?,
            ));
        }
        if items.is_empty() {
            return Ok(());
        }
        if let Some(s) = self.changes.set_cells(self.src.as_ref(), &items).pop() {
            return Err(Msg::CannotCommit.fill(&[&s.reason]));
        }
        // NV-12: 直した行は、保存か移動の操作まで表の元の位置に留める。
        for (r, _, _) in cells {
            self.stay.insert(r.clone());
        }
        self.regrid = true;
        Ok(())
    }

    /// TR-7: 木の画面のクリック。フォルダは選び、開閉の印で開く・閉じる。右の行は選び、選んでいる行をもう一度で
    /// 表のその行へ。狭い画面のタブの行は欄の切り替え。行の操作の窓の項目は実行し、窓の外は閉じる。
    pub(crate) fn tree_click(&mut self, x: u16, y: u16) {
        let Some(ft) = self.folder_tree.as_ref() else {
            return;
        };
        if ft.menu.is_some() {
            let hit = menu_geom(self, ft)
                .and_then(|(gx, top, iw, vis)| popup::hit(x, y, gx, top, iw, vis));
            match hit {
                Some(Some(k)) => {
                    if let Some(t) = self.folder_tree.as_mut() {
                        t.menu = Some(k);
                    }
                    self.tree_action(Action::Run);
                }
                Some(None) => {}
                None => {
                    if let Some(t) = self.folder_tree.as_mut() {
                        t.menu = None;
                    }
                }
            }
            return;
        }
        let (w, limit) = popup::screen(self);
        let by = body_y(self);
        let Some(ry) = (y as usize).checked_sub(by) else {
            return;
        };
        let g = geo(w, body_h(self, limit + 2));
        let x = x as usize;
        if g.tabs == 1 && ry == 0 {
            let (t1, _) = tab_texts(ft);
            let pane = if x < width(&t1) {
                Pane::Folders
            } else {
                Pane::Rows
            };
            if let Some(t) = self.folder_tree.as_mut() {
                t.focus = pane;
            }
            return;
        }
        let ry = ry - g.tabs;
        // 窓の中の (桁, 行)。枠の上なら None。
        let inner = |(left, pw): (usize, usize)| -> Option<(usize, usize)> {
            (x > left && x + 1 < left + pw && ry > 0 && ry + 1 < g.ph)
                .then(|| (x - left - 1, ry - 1))
        };
        let show_left = g.two || ft.focus == Pane::Folders;
        let show_right = g.two || ft.focus == Pane::Rows;
        if let Some((cx, r)) = inner(g.left).filter(|_| show_left) {
            let shown = ft.shown();
            let vis = g.ph.saturating_sub(2);
            let pos = shown.iter().position(|&f| f == ft.sel).unwrap_or(0);
            let Some(&f) = shown.get(r + scroll(pos, vis)) else {
                return;
            };
            let folder = &ft.tree.folders[f];
            // 開閉の印の桁: 選びの印(1桁)と字下げの後ろの2桁。
            let mark = 1 + 2 * folder.depth;
            let on_mark = !folder.kids.is_empty() && (mark..mark + 2).contains(&cx);
            let key = folder.key.clone();
            let t = self.folder_tree.as_mut().expect("tree");
            if on_mark {
                toggle(t, &key, true);
            }
            if t.sel != f {
                t.sel = f;
                t.item = 0;
            }
            t.focus = Pane::Folders;
        } else if let Some((cx, r)) = inner(g.right).filter(|_| show_right) {
            // 1行目は列の見出し。
            let Some(r) = r.checked_sub(1) else {
                return;
            };
            let vis = g.ph.saturating_sub(3);
            let k = r + scroll(ft.item, vis);
            if k >= ft.items().len() {
                return;
            }
            let again = ft.item == k && ft.focus == Pane::Rows;
            // tree.url-click-open: 選んでいる行の URL の値のもう一度のクリックは、表へ移らずに開く。
            let url = url_at(self, ft, g.right.1.saturating_sub(2), k, cx);
            let t = self.folder_tree.as_mut().expect("tree");
            t.item = k;
            t.focus = Pane::Rows;
            match (again, url) {
                (true, Some(url)) => self.open_url(&url),
                (true, None) => self.tree_show_in_table(),
                (false, _) => {}
            }
        }
    }
}

/// 行の名前(右の欄と同じ、表のノートの欄の見せ方。空になれば元の名前。screen.note-name-everywhere)。
fn row_name(app: &App, r: &RowId) -> String {
    let name = super::view::note_name(app, r);
    one_line(&if name.trim().is_empty() {
        app.src.label(r)
    } else {
        name
    })
}

/// フォルダを開く・閉じる(子のあるフォルダだけ)。
fn toggle(ft: &mut FolderTree, key: &str, has_kids: bool) {
    if !has_kids {
        return;
    }
    if !ft.folded.remove(key) {
        ft.folded.insert(key.to_string());
    }
}

/// 木で、表の行 `cur` のフォルダとその行を選ぶ。
fn select_row(ft: &mut FolderTree, cur: &RowId) {
    let Some(i) = ft.rows.iter().position(|r| r == cur) else {
        return;
    };
    if let Some(f) = ft.tree.folders.iter().position(|f| f.rows.contains(&i)) {
        ft.sel = f;
        ft.item = ft.tree.folders[f]
            .rows
            .iter()
            .position(|&k| k == i)
            .unwrap_or(0);
        // 閉じた親があれば開く(木を開いた直後は全部開いているので何もしない)。
        let mut up = ft.tree.folders[f].parent;
        while let Some(p) = up {
            ft.folded.remove(&ft.tree.folders[p].key);
            up = ft.tree.folders[p].parent;
        }
    }
}

/// 狭い画面のタブの行の2つの文字(選んでいる欄に `>`)。
fn tab_texts(ft: &FolderTree) -> (String, String) {
    let mark = |p: Pane| if ft.focus == p { ">" } else { " " };
    (
        format!(" {}{} ", mark(Pane::Folders), Msg::TreeFolders.text()),
        format!(" {}{} ", mark(Pane::Rows), Msg::TreeRows.text()),
    )
}

/// 選んだものの見た目(色なしでは反転。色に頼らず `>` も付ける。SR-15)。
fn sel_style(app: &App, focused: bool) -> Style {
    match (super::look::look(app), focused) {
        (Some(l), true) => l.selected(),
        (None, true) => Style::default().add_modifier(Modifier::REVERSED),
        (_, false) => Style::default().add_modifier(Modifier::BOLD),
    }
}

/// 左の欄の中身: 見せるフォルダ(字下げ・開閉の印・名前・下までの行の数)。
fn folder_lines(app: &App, ft: &FolderTree, w: usize, vis: usize) -> Vec<Line<'static>> {
    let shown = ft.shown();
    let pos = shown.iter().position(|&f| f == ft.sel).unwrap_or(0);
    shown
        .into_iter()
        .skip(scroll(pos, vis))
        .take(vis)
        .map(|f| {
            let d = &ft.tree.folders[f];
            let sel = f == ft.sel;
            let mark = if d.kids.is_empty() {
                "  "
            } else if ft.folded.contains(&d.key) {
                "▸ "
            } else {
                "▾ "
            };
            let head = format!(
                "{}{}{mark}",
                if sel { ">" } else { " " },
                "  ".repeat(d.depth)
            );
            let count = d.count.to_string();
            let name_w = w.saturating_sub(width(&head) + width(&count) + 1);
            let text = format!(
                "{head}{} {count}",
                fit(&sanitize(&d.name), name_w, Align::Left)
            );
            let st = if sel {
                sel_style(app, ft.focus == Pane::Folders)
            } else {
                Style::default()
            };
            Line::from(Span::styled(fit(&text, w, Align::Left), st))
        })
        .collect()
}

/// 右の欄の値の欄: 列の名前・見出し・幅・各行の見せる値・各行の行き先(cell-view.url-full-target)。
struct RightCol {
    name: String,
    title: String,
    w: usize,
    vals: Vec<String>,
    urls: Vec<Option<String>>,
}

/// 値を1行目だけにして、制御文字を置き換える。
fn one_line(s: &str) -> String {
    sanitize(s.lines().next().unwrap_or_default())
}

/// 右の欄の段組み: 各行の名前、名前の欄の幅、入る値の欄(左から)。行の各桁は「選びの印(1桁)・名前・
/// (2桁の空き・値)…」。描く `row_lines` とクリックの `tree_click`(tree.url-click-open)が同じ段組みを使う。
fn right_cols(app: &App, items: &[&RowId], w: usize) -> (Vec<String>, usize, Vec<RightCol>) {
    // screen.note-name-everywhere: 名前は表のノートの欄と同じ見せ方(`.md` を除き、note_path と note_name に従う)。
    // 空になる名前は元の名前(カンバンの札と同じ)。
    let names: Vec<String> = items.iter().map(|r| row_name(app, r)).collect();
    let head = super::view::LABEL_HEADER.text();
    // 名前の欄はいちばん長い名前まで(幅の半分まで)、列の欄はいちばん長い値まで(24 桁まで)。入る列だけ。
    let nw = names
        .iter()
        .map(|n| width(n))
        .chain([width(head)])
        .max()
        .unwrap_or(4)
        .min((w.saturating_sub(1) / 2).max(8));
    // 列の見出しは表の列の見出しと同じ displayName(base-view.display-name-everywhere)。
    let mut cols: Vec<RightCol> = Vec::new();
    let mut used = 1 + nw;
    for c in &app.cols {
        let title = sanitize(&app.title(c));
        // navigation.value-labels-cells: 名前のある値は名前で(URL の行き先は素の値から)。
        let vals: Vec<String> = items
            .iter()
            .map(|r| one_line(&super::cell::shown_plain(app, r, c)))
            .collect();
        let urls: Vec<Option<String>> = items
            .iter()
            .map(|r| app.link_url(&one_line(&app.plain(r, c))))
            .collect();
        let cw = vals
            .iter()
            .map(|v| width(v))
            .chain([width(&title)])
            .max()
            .unwrap_or(1)
            .clamp(1, 24);
        if used + 2 + cw > w {
            break;
        }
        used += 2 + cw;
        cols.push(RightCol {
            name: c.clone(),
            title,
            w: cw,
            vals,
            urls,
        });
    }
    (names, nw, cols)
}

/// tree.url-click-open: 右の欄の行 `k`(選んだフォルダの直下の行の添字)の、欄の中の桁 `cx` にある値の欄の
/// 値の全体が http・https の URL なら、その URL。`w` は欄の中の幅。
fn url_at(app: &App, ft: &FolderTree, w: usize, k: usize, cx: usize) -> Option<String> {
    let items: Vec<&RowId> = ft.items().iter().map(|&i| &ft.rows[i]).collect();
    let row = *items.get(k)?;
    let (_, nw, cols) = right_cols(app, &items, w);
    let mut x = 1 + nw;
    for c in &cols {
        x += 2;
        if (x..x + c.w).contains(&cx) {
            return app.value_url(row, &c.name);
        }
        x += c.w;
    }
    None
}

/// 右の欄の中身: 列の見出しと、選んだフォルダの直下の行(ノートの名前と今のビューの列)。
fn row_lines(app: &App, ft: &FolderTree, w: usize, vis: usize) -> Vec<Line<'static>> {
    let items: Vec<&RowId> = ft.items().iter().map(|&i| &ft.rows[i]).collect();
    if items.is_empty() {
        return vec![Line::from(fit(Msg::TreeEmptyFolder.text(), w, Align::Left))];
    }
    let head = super::view::LABEL_HEADER.text();
    let (names, nw, cols) = right_cols(app, &items, w);
    let faint = super::look::look(app).map_or_else(
        || Style::default().add_modifier(Modifier::BOLD),
        |l| l.faint(),
    );
    let mut out = Vec::new();
    let mut h = format!(" {}", fit(head, nw, Align::Left));
    for c in &cols {
        h.push_str(&format!("  {}", fit(&c.title, c.w, Align::Left)));
    }
    out.push(Line::from(Span::styled(fit(&h, w, Align::Left), faint)));
    let vis = vis.saturating_sub(1);
    let skip = scroll(ft.item, vis);
    for (k, name) in names.iter().enumerate().skip(skip).take(vis) {
        let sel = k == ft.item;
        let mut t = format!(
            "{}{}",
            if sel { ">" } else { " " },
            fit(name, nw, Align::Left)
        );
        for c in &cols {
            let shown = fit(&c.vals[k], c.w, Align::Left);
            // cell-view.url-full-target: 切って見せた URL にも、全体の URL を行き先に付ける(窓の中の桁で覚える)。
            if let Some(url) = &c.urls[k] {
                app.url_spots
                    .push(width(&t) + 2, out.len(), shown.clone(), url);
            }
            t.push_str(&format!("  {shown}"));
        }
        let st = if sel {
            sel_style(app, ft.focus == Pane::Rows)
        } else {
            Style::default()
        };
        out.push(Line::from(Span::styled(fit(&t, w, Align::Left), st)));
    }
    out
}

/// 木の画面の全部(ヘッダー・窓・下の帯・メッセージ行)。
pub(crate) fn render(app: &App, w: usize, h: usize) -> Vec<Line<'static>> {
    let Some(ft) = app.folder_tree.as_ref() else {
        return vec![Line::from(" ".repeat(w)); h];
    };
    let sep = app
        .tree_spec
        .as_ref()
        .map_or(folder_tree::DEFAULT_SEPARATOR, |(s, _)| {
            s.separator.as_str()
        });
    let mut lines = super::bands::top_lines(app, w);
    lines.push(super::bands::header(app, w));
    for _ in 0..super::bands::bar_padding(app) {
        lines.push(Line::from(" ".repeat(w)));
    }
    let bh = h.saturating_sub(lines.len() + 2);
    let g = geo(w, bh);
    // tree.move-row-pick: 移す先を選んでいる間は、左の欄の題で移している行を示す。
    let left_title = match &ft.moving {
        Some(r) => format!("{}: {}", Msg::TreeMoveTo.text(), row_name(app, r)),
        None => Msg::TreeFolders.text().to_string(),
    };
    let left = |pw: usize| {
        panel(
            app,
            &left_title,
            folder_lines(app, ft, pw.saturating_sub(2), g.ph.saturating_sub(2)),
            pw,
            g.ph,
            ft.focus == Pane::Folders,
        )
    };
    let right = |pw: usize| {
        let title = format!("{}: {}", Msg::TreeRows.text(), ft.path_of(ft.sel, sep));
        panel(
            app,
            &title,
            row_lines(app, ft, pw.saturating_sub(2), g.ph.saturating_sub(2)),
            pw,
            g.ph,
            ft.focus == Pane::Rows,
        )
    };
    // cell-view.url-full-target: 右の欄が覚えた所を、窓の枠(1桁・1行)と窓の位置の分だけずらす。
    let mark = app.url_spots.len();
    if g.two {
        let y0 = lines.len();
        lines.extend(side_by_side(vec![left(g.left.1), right(g.right.1)]));
        app.url_spots.shift(mark, g.right.0 + 1, y0 + 1);
    } else {
        let (t1, t2) = tab_texts(ft);
        let st = |p: Pane| {
            if ft.focus == p {
                sel_style(app, true)
            } else {
                Style::default()
            }
        };
        let tabs = vec![
            Span::styled(t1, st(Pane::Folders)),
            Span::raw(" "),
            Span::styled(t2, st(Pane::Rows)),
        ];
        let used: usize = tabs.iter().map(|s| width(&s.content)).sum();
        let mut tabs = tabs;
        if used < w {
            tabs.push(Span::raw(" ".repeat(w - used)));
        }
        lines.push(Line::from(tabs));
        let y0 = lines.len();
        lines.extend(match ft.focus {
            Pane::Folders => left(w),
            Pane::Rows => right(w),
        });
        app.url_spots.shift(mark, 1, y0 + 1);
    }
    let body = h.saturating_sub(2);
    while lines.len() < body {
        lines.push(Line::from(" ".repeat(w)));
    }
    lines.truncate(body);
    // TR-5: 行の操作の窓。
    if let (Some(sel), Some((x, top, iw, vis))) = (ft.menu, menu_geom(app, ft)) {
        let fr = popup::frame(app);
        let tw = iw - 2;
        let mut out = vec![(
            popup::top_edge(fr, Msg::KeyTreeMenu.text(), tw),
            Style::default(),
        )];
        for (i, (_, label)) in menu_items(app, ft).into_iter().enumerate().take(vis) {
            let st = if i == sel {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
            let t = format!("{}{label}", if i == sel { "> " } else { "  " });
            out.push((fr.side(&fit(&t, tw, Align::Left)), st));
        }
        out.push((fr.bottom(tw), Style::default()));
        popup::blit(app, &mut lines, x, top, iw, w, out);
    }
    // REL-8: 画面の型のメニューの窓(木から開いたとき)。
    super::screen_menu::overlay(app, &mut lines, w);
    // workspace.switch-open: お気に入りのワークスペースの切り替えの一覧。
    super::switch::overlay(app, &mut lines, w);
    super::key_notice::overlay(app, &mut lines, w);
    // パレット(木から開いたとき)。
    if app.mode == Mode::Palette {
        super::help::palette_overlay(app, &mut lines, w);
    }
    lines.push(super::bands::footer(app, w));
    lines.push(super::bands::message(app, w));
    lines
}
