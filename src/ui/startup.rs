//! 起動(`impl App` の続き。タスク 8): 設定(CLI-3・SR-13)、読むだけ(WB-15)、見た目の状態(SR-11・SR-12)。
//! 見た目の状態は、対象(`.base` のパス、`.base` なしならフォルダのパス)とビューの名前ごとに、
//! 呼ぶ側が渡す置き場(既定は `$XDG_STATE_HOME/mdgrid/`)に置く。ノートのフォルダには書かない(SR-11)。
//! 起動とビューの切り替えで読み、ビューの切り替えと終了で書く。一時的な並べ替え(NV-3)と固定は残さない。
//! 起動で開くビューは先頭(`--view` があればそれ。BV-13)で、前に選んだビューは起動に使わない。

use super::app::{App, ColorMode};
use super::keymap::{Action, Mode};
use mdgrid::base::Base;
use mdgrid::config::{self, Config, ViewState};
use mdgrid::i18n::Msg;
use std::path::{Path, PathBuf};

/// 読むだけで開いているときに、編集・保存のキーで出す文(WB-15)。`READONLY.into()` で今の言語の文。
pub(crate) const READONLY: Msg = Msg::OpenedReadOnly;

/// 見た目の状態の置き場と対象(SR-11・SR-12)。
pub(crate) struct Store {
    pub dir: PathBuf,
    pub target: PathBuf,
    /// 今のビューの状態を読んで当てた(書いてよい)。
    pub shown: bool,
}

/// 起動のときに App に当てるもの(main が引数と設定から作る)。
pub struct Startup {
    pub config: Config,
    /// 設定を読んだときの警告(CLI-3)。キーの警告と合わせてメッセージ行に出す。
    pub warnings: Vec<String>,
    /// `--readonly`(WB-15)。
    pub readonly: bool,
    /// `--no-color`(CLI-2・SR-10)。
    pub no_color: bool,
    /// 見た目の状態の置き場。None なら読まず書かない。
    pub state_dir: Option<PathBuf>,
    /// mdgrid のビュー(`views.toml`)の置き場(BV-17・BV-20)。None なら読まず書かない。
    pub config_dir: Option<PathBuf>,
    /// 見た目の状態と mdgrid のビューの対象(`.base` かフォルダのパス)。
    pub target: PathBuf,
    /// `.base`・ヘッダーの名前・`--view` で選んだビュー(None なら先頭。BV-13)。
    pub base: Option<(Base, String, Option<usize>)>,
}

impl App {
    /// 起動の設定を当てて、表を開く。
    pub fn start(&mut self, s: Startup) {
        let mut warnings = s.warnings;
        // 色を使わない起動では、端末の地の明るさを問い合わせない(SR-39)。
        if s.no_color {
            self.color = ColorMode::None;
        }
        // condition.marker・notice.marker・notify.marker: 開く表の印の名前の条件・通知の欄・知らせを、全体の設定に重ねる。
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let (config, warns) = config::for_table(&s.config, &s.target, home.as_deref());
        warnings.extend(warns);
        warnings.extend(self.configure(&config));
        // CE-25: 作る場所の一覧(起動の引数の順。`.base` はそのフォルダ。同じフォルダは1つ)。
        self.note.places = super::new_note::places(self.src.as_ref(), &s.target, s.base.is_some());
        if s.readonly {
            self.set_readonly();
        }
        // CLI-18: 登録した表は views.toml と同じ設定のフォルダ。WS-1: ワークスペースも。
        if let Some(dir) = &s.config_dir {
            let (places, warns) = mdgrid::places::load(dir);
            self.registered = places;
            warnings.extend(warns);
            let (ws, warns) = mdgrid::workspace::load(dir);
            self.workspaces = ws;
            warnings.extend(warns);
            // workspace.switch-button: ヘッダーの切り替えのボタンを出すかを決めるため、お気に入りを先に読む。
            self.favorites = mdgrid::favorites::entries(dir);
        }
        // WS-6: 範囲を決める(-w → 印 → workspaces.toml → 検知 → 登録した表)。
        if let Some(e) = self.resolve_scope(&s.target, &s.config.workspace_detect) {
            warnings.push(e);
        }
        // routine.opt-in: 範囲の表のうち、印に `runs` を書いた表がルーチンの表(書き方が違えば警告して外す)。
        warnings.extend(self.configure_routine(&s.target));
        // stack.page-store: 範囲のページ(読めない行は警告して飛ばす。stack.rs)。
        warnings.extend(self.load_pages(&s.target, s.config_dir.as_deref()));
        // TR-2: 印に書いた木の設定(書き方が違えば警告して木を出さない)。
        let (tree, warns) = mdgrid::workspace::marker_tree(&s.target);
        self.tree_spec = tree;
        warnings.extend(warns);
        // GA-1: 印に書いたガントの設定(書き方が違えば警告して設定を外す。推定は別に効く)。
        let (gantt, warns) = mdgrid::workspace::marker_gantt(&s.target);
        self.gantt_spec = gantt;
        warnings.extend(warns);
        // KB-1: 印に書いたカンバンの設定(書き方が違えば警告して設定を外す。推定は別に効く)。
        let (kanban, warns) = mdgrid::workspace::marker_kanban(&s.target);
        self.kanban_spec = kanban;
        warnings.extend(warns);
        // navigation.parent-child-config: 印に書いた親子の設定(表でないか key が無ければ警告して外す。列が表に
        // 無いことは読み終えてから確かめる)。
        let (children, warns) = mdgrid::workspace::marker_children(&s.target);
        self.children_spec = children;
        warnings.extend(warns);
        // cell-edit.children-closed-by・cell-edit.children-reopen: 同じ children の closed_by と on_reopen(親子の設定を
        // 使うときだけ。closed_by の無い reopen・ask は警告して keep)。
        self.children_reopen = mdgrid::tree::ReopenSpec::default();
        if self.children_spec.is_some() {
            let (reopen, warns) = mdgrid::workspace::marker_children_reopen(&s.target);
            self.children_reopen = reopen.map(|(r, _)| r).unwrap_or_default();
            warnings.extend(warns);
        }
        // base-view.table-sort: 印に書いた表の既定の並べ替え(書き誤りの決まりは警告して外す。列が表に無いことは読み終えて
        // から確かめる)。`.base` のビューと mdgrid のビューとビューの無い表に置く。
        let (table_sort, warns) = mdgrid::workspace::marker_sort(&s.target);
        self.table_sort = table_sort.unwrap_or_default();
        warnings.extend(warns);
        // CH-1: 印に書いたグラフの設定(書き方が違うグラフは警告して外す。無くても推定で開ける)。
        let (charts, warns) = mdgrid::workspace::marker_chart(&s.target);
        self.chart_specs = charts;
        warnings.extend(warns);
        // SR-44: ワークスペースと表の範囲の層を重ね、表で決まる add_frontmatter(WB-3)を読み込みの前に渡す。
        warnings.extend(self.collect_scope_layers(&s.target, s.config_dir.as_deref()));
        warnings.extend(self.apply_profile());
        self.src
            .set_add_frontmatter(self.prof.resolved.add_frontmatter);
        // NV-25: 既定のビュー(ビューを名前で指定していなければ、開いたあとに選ぶ)。
        let default_view = s
            .config_dir
            .as_ref()
            .and_then(|d| mdgrid::views::load_default_view(d, &s.target));
        let named = matches!(&s.base, Some((_, _, Some(_))));
        // BV-20: mdgrid のビューは開く前に読む(壊れていれば警告してタブなし)。
        warnings.extend(self.load_native(s.config_dir, &s.target));
        self.store = s.state_dir.map(|dir| Store {
            dir,
            target: s.target,
            shown: false,
        });
        if let Some((mut base, name, view)) = s.base {
            base.set_table_sort(&self.table_sort.rules);
            // BV-13: 起動は先頭のビュー(`--view` があればそれ)。
            self.set_base(base, name, view.unwrap_or(0));
        } else {
            self.cols.clear();
            self.hidden.clear();
            self.restore_state();
            self.refresh();
        }
        // NV-25・BV-13: 既定のビューがあれば開く(無くなっていれば警告せず先頭のまま)。`--view` と登録した表の
        // ビューは、このあと main が名前で選び直す。
        if let (false, Some(d)) = (named, default_view) {
            if let Some(i) = self.view_names().iter().position(|v| *v == d) {
                if i != self.view_index() {
                    self.select_view(i);
                }
            }
        }
        if !warnings.is_empty() {
            self.message = Some(warnings.join(" / "));
        }
        // keyboard.changes-notice: 既定のキーが変わった版を初めて起動したら、開いた画面の上に一度だけ知らせる。
        // 読むだけの起動(WB-15)では、版の記録も書かず知らせない。
        if !s.readonly {
            let dir = self.version_dir.clone();
            self.notice_key_changes(dir.as_deref(), &config);
        }
    }

    /// WB-15: 空にする・取り消し・やり直し・保存・新しいノートと、詳細の表示の編集のキーを表から外し
    /// (下の帯・ヘルプ・パレットに出さない)、押したら「読むだけ」と出す。表の Enter は見出しの行の開閉に残す。
    fn set_readonly(&mut self) {
        self.readonly = true;
        let mut locked = Vec::new();
        self.keys.retain(|b| {
            let off = matches!(
                b.action,
                Action::Clear
                    | Action::Save
                    | Action::Undo
                    | Action::Redo
                    | Action::NewNote
                    // routine.readonly・ai.proposal-notice: ルーチンの回を作る・AI の案を入れるキーも外す。
                    | Action::RoutineRuns
                    | Action::AiProposals
            ) || (b.mode == Mode::Detail && b.action == Action::Edit);
            if off {
                locked.push((b.mode, b.key));
            }
            !off
        });
        for b in &mut self.keys {
            if b.mode == Mode::Table && b.action == Action::Edit {
                b.msg = mdgrid::i18n::Msg::KeyToggleGroup;
                b.label = b.msg.ja();
                b.rank = 0;
            }
        }
        self.locked = locked;
    }

    /// 今のビューの状態の場所(置き場の中のフォルダとビューの名前)。`.base` なしの既定の表なら名前は空。
    /// mdgrid のビューは置き場の中の別のフォルダ(`.base` のビューと同じ名前でもぶつからない。BV-20)。
    fn state_slot(&self, dir: &Path) -> (PathBuf, String) {
        if let Some(nv) = self.native_view() {
            return (dir.join(super::native_views::STATE_DIR), nv.name.clone());
        }
        let name = self
            .base
            .as_ref()
            .and_then(|b| b.base.views.get(b.view))
            .map(|v| v.name.clone())
            .unwrap_or_default();
        (dir.to_path_buf(), name)
    }

    /// 今のビューの見た目の状態を読み、幅と畳んだまとまりを当てる(SR-12)。並びと隠す列は、
    /// 列が表に現れたときに `add_column` で当てる。無い・壊れている → 既定。
    /// mdgrid のビューは、状態が今の定義の指紋を持てば(表で変えた分の重ね)それを、持たなければ定義の
    /// 並び・隠す列・ビューの設定を当てる。幅と畳んだまとまりはどちらも状態から(BV-20)。
    pub(crate) fn restore_state(&mut self) {
        self.restore_state_only();
        // SR-44: ビューの範囲の層(ビューの設定)が変わったので重ね直す。
        self.apply_profile();
    }

    fn restore_state_only(&mut self) {
        let slot = self.store.as_ref().map(|st| self.state_slot(&st.dir));
        let marker = self.marker_order();
        if let (Some(st), Some((dir, view))) = (&mut self.store, slot) {
            let (saved, before) = config::load_state_with_base(&dir, &st.target, &view);
            self.saved = saved;
            // screen.state-store-follow-order: 印の order が覚えたときから変わったら、order に合わせ、人の動かした
            // 列のうち食い違わないものだけを残す。控えの無い前の版の並びは、order に合わせる
            // (tbd~screen.state-store-legacy-order)。
            if let Some(now) = &marker {
                match before {
                    Some(b) if &b == now => {}
                    Some(b) => self.saved.order = config::follow_order(&b, &self.saved.order, now),
                    None if !self.saved.order.is_empty() => self.saved.order.clone_from(now),
                    None => {}
                }
            }
            st.shown = true;
            // NV-17: ビューの設定もビューごとの状態から。
            self.settings = self.saved.settings.clone();
            for (c, w) in &self.saved.widths {
                self.widths.insert(c.clone(), (*w).max(1) as usize);
            }
            self.folded.extend(self.saved.folded.iter().cloned());
            // navigation.parent-child-fold-remember: 畳んだ親の行も。今は無い行の名前は、当たらないだけ。
            self.tree_folded.extend(
                config::load_tree_folded(&dir, &st.target, &view)
                    .into_iter()
                    .map(mdgrid::source::RowId),
            );
        } else {
            self.saved = ViewState::default();
            self.settings = Default::default();
        }
        if let Some(nv) = self.native_view().cloned() {
            let fp = super::native_views::fingerprint(&nv);
            if self.saved.view.as_deref() == Some(fp.as_str()) {
                return;
            }
            self.saved.order = nv.order;
            self.saved.hidden = nv.hidden;
            self.saved.settings = nv.settings.clone();
            self.settings = nv.settings;
        }
    }

    /// screen.state-store-follow-order: 今のビューの印(`.base`・印の `[table.base]`)の `order`。mdgrid のビューと、
    /// `order` の無いビューでは None。
    pub(crate) fn marker_order(&self) -> Option<Vec<String>> {
        if self.native_view().is_some() {
            return None;
        }
        self.base
            .as_ref()
            .and_then(|b| b.base.views.get(b.view))
            .map(|v| v.order.clone())
            .filter(|o| !o.is_empty())
    }

    /// 表に新しく現れた列を置く(SR-12): 状態の並びにある列はその順の位置に、状態で隠した列は隠し、
    /// 状態に無い列は右に足す。読み込みの途中で列が少しずつ増えても、読み終わりは `apply_state` と同じ並び。
    pub(crate) fn add_column(&mut self, id: &str) {
        let order = &self.saved.order;
        let idx = |c: &str| order.iter().position(|x| x == c);
        let pos = match idx(id) {
            Some(si) => self
                .cols
                .iter()
                .position(|c| idx(c).is_none_or(|k| k > si))
                .unwrap_or(self.cols.len()),
            None => self.cols.len(),
        };
        // 並びのある mdgrid のビューでは、並びに無い列は隠した列にする(`+` と設定の画面で出せる)。
        if self.saved.hidden.iter().any(|h| h == id) || self.native_extra(order, id) {
            self.hidden.push((id.to_string(), pos, false));
        } else {
            self.cols.insert(pos, id.to_string());
        }
    }

    /// 読み終わって見える列が無ければ(状態で全部の列を隠した)、最後に隠した列を戻す
    /// (最後の列は隠せない決まり。NV-4)。
    pub(crate) fn keep_one_column(&mut self) {
        if self.progress.done && self.cols.is_empty() {
            if let Some((c, _, _)) = self.hidden.pop() {
                self.cols.push(c);
            }
        }
    }

    /// 今の見た目の状態(一時的な並べ替え・固定・選択は入れない。SR-12)。
    pub(crate) fn view_state(&self) -> ViewState {
        // 隠した列は、戻したときの位置に入れた並びにする(`+` の逆の順に戻す)。
        let mut order = self.cols.clone();
        for (c, j, _) in self.hidden.iter().rev() {
            order.insert((*j).min(order.len()), c.clone());
        }
        let mut hidden: Vec<String> = self.hidden.iter().map(|(c, _, _)| c.clone()).collect();
        // 読み込みの途中で終えたときは、まだ現れていない列の状態を捨てない。
        if !self.progress.done {
            for c in &self.saved.order {
                if !order.contains(c) {
                    order.push(c.clone());
                }
            }
            for c in &self.saved.hidden {
                if !hidden.contains(c) && !self.cols.contains(c) {
                    hidden.push(c.clone());
                }
            }
        }
        let mut widths: Vec<(String, u16)> = self
            .widths
            .iter()
            .map(|(c, w)| (c.clone(), (*w).min(u16::MAX as usize) as u16))
            .collect();
        widths.sort();
        let mut folded: Vec<String> = self.folded.iter().cloned().collect();
        folded.sort();
        ViewState {
            order,
            hidden,
            widths,
            folded,
            view: None,
            // NV-17: App の設定を入れる(入れないと保存のたびに消える)。
            settings: self.settings.clone(),
        }
    }

    /// 見た目の状態を書く(SR-12。終了とビューの切り替え)。読むだけ(WB-15)では書かない。
    pub(crate) fn persist_state(&mut self) {
        if self.readonly {
            return;
        }
        let Some(st) = &self.store else {
            return;
        };
        if !st.shown {
            return;
        }
        let (dir, view) = self.state_slot(&st.dir);
        let mut state = self.view_state();
        // mdgrid のビューの状態は、どの定義の上に重ねたかの指紋を持つ(BV-20)。
        state.view = self.native_view().map(super::native_views::fingerprint);
        // screen.state-store-arranged-only: 列の並びと隠す列は、人が動かすか隠したときだけ覚える(並びが状態の無いときと
        // 同じで隠した列も無ければ書かない)。覚えるときは、そのときの印の order の控えを添える。
        let mut base = None;
        if self.native_view().is_none() {
            let marker = self.marker_order();
            let natural = marker.as_ref().unwrap_or(&self.built.natural);
            if state.hidden.is_empty() && &state.order == natural {
                state.order.clear();
            } else {
                base = marker;
            }
        }
        if let Err(e) =
            config::save_state_with_base(&dir, &st.target, &view, &state, base.as_deref())
        {
            self.message = Some(Msg::StateUnwritable.fill(&[&e]));
            return;
        }
        // navigation.parent-child-fold-remember: 畳んだ親の行(今の表にある行だけ。消えた行の名前は捨てる)。
        let mut rows: Vec<String> = self
            .tree_folded
            .iter()
            // 親子で並べていない間(木が空)は、覚えた分をそのまま残す。
            .filter(|r| self.tree.is_empty() || self.tree.contains_key(*r))
            .map(|r| r.0.clone())
            .collect();
        rows.sort();
        if let Err(e) = config::save_tree_folded(&dir, &st.target, &view, &rows) {
            self.message = Some(Msg::StateUnwritable.fill(&[&e]));
        }
    }
}
