//! 画面の状態(`App`)と、意図(`Action`)を受けて状態を変える `App::apply`。
//! 描画(view)も入力(keymap)も、状態を直接は書き換えない。
//! `apply` は振り分けだけにし、機能ごとの処理は `impl App` の続きとして別のファイルに置く
//! (grid.rs: 表の組み立てと列、nav.rs: 移動・検索・絞り込み・選択、detail.rs: 詳細の表示、
//! input.rs: 入力ボックス、calendar.rs: 日付のカレンダー、review.rs: 保存の確認、new_note.rs: 新しいノート、help.rs・external.rs)。
//! 核には `Source`・`Changes`・`Base` だけを通して触れる(SC-14)。

use super::detail::Detail;
use super::external::Clipboard;
use super::grid::{BaseFile, Drag, Slot};
use super::help::{HelpState, PaletteState};
use super::input::Input;
use super::keymap::{self, Action, Binding, Mode};
use super::nav::Prompt;
use super::review::Review;
use super::screens::Screen;
use super::settings::Draft;
use super::view;
use mdgrid::changes::Changes;
use mdgrid::config::Config;
use mdgrid::i18n::Msg;
use mdgrid::print::today_now;
use mdgrid::source::{RowId, Source};
use mdgrid::theme::Theme;
use mdgrid::types::{DateFormat, Kind, WeekStart};
use mdgrid::vault::Progress;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::collections::{HashMap, HashSet};

/// 色の出し方(SR-10・SR-15)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    None,
    Indexed,
    Rgb,
}

impl ColorMode {
    /// 環境変数から決める: `NO_COLOR`(空でない)か `TERM=dumb` で色なし、`COLORTERM` が truecolor / 24bit でなければ 256 色。
    pub fn detect(env: impl Fn(&str) -> Option<String>) -> ColorMode {
        if env("NO_COLOR").is_some_and(|v| !v.is_empty()) || env("TERM").as_deref() == Some("dumb")
        {
            return ColorMode::None;
        }
        match env("COLORTERM").as_deref() {
            Some("truecolor" | "24bit") => ColorMode::Rgb,
            _ => ColorMode::Indexed,
        }
    }
}

/// `TERM=dumb` か(SR-10)。そこでは色に加えて絵文字も出さない(値の中の絵文字は `?` に置き換えて描く)。
pub fn dumb_terminal(env: impl Fn(&str) -> Option<String>) -> bool {
    env("TERM").as_deref() == Some("dumb")
}

pub struct App {
    pub(crate) src: Box<dyn Source>,
    pub(crate) changes: Changes,
    pub(crate) mode: Mode,
    /// 開いた `.base` と選んだビュー(BV-13)。None なら既定の表(BV-1)。
    pub(crate) base: Option<BaseFile>,
    /// 組み立てた表の行(並べ替え・絞り込みの後。グループの順)。
    pub(crate) rows: Vec<RowId>,
    /// groupBy の見出しと rows の範囲(BV-5)。
    pub(crate) groups: Vec<(String, std::ops::Range<usize>)>,
    /// 畳んだグループの見出し(SR-2)。
    pub(crate) folded: HashSet<String>,
    /// NV-27: 親子で並べたときの行ごとの深さ・子の有無・親(並べていなければ空)と、畳んだ親の行。
    pub(crate) tree: std::collections::HashMap<RowId, mdgrid::tree::Node<RowId>>,
    pub(crate) tree_folded: HashSet<RowId>,
    /// navigation.parent-child-away-mark: グループ分けで、親が今の表の別のまとまりにある子のまとまりに添える薄い親の
    /// 行。鍵は、添えた行のすぐ下に来るそのまとまりの行(添えた行は `rows` に入れない。数えず、選べない)。
    pub(crate) tree_ghosts: std::collections::HashMap<RowId, Vec<super::grid::Ghost>>,
    /// navigation.parent-child-away-mark: 行の祖先のうち、薄い行として添えた数(まとまりの見出しを出さないガントは
    /// その分だけ字下げを減らす)。
    pub(crate) tree_lift: std::collections::HashMap<RowId, usize>,
    /// navigation.parent-child-away-mark: 画面の行(`slots` の添字)のうち、添えた薄い行の、添えた先の行(`rows` の
    /// 添字)と `tree_ghosts` の何番目か。
    pub(crate) ghost_slots: std::collections::HashMap<usize, (usize, usize)>,
    /// NV-28: WBS の番号と、子のある行の進み具合(%)。WBS を出さなければ空。
    pub(crate) wbs_num: std::collections::HashMap<RowId, String>,
    pub(crate) wbs_pct: std::collections::HashMap<RowId, u8>,
    /// BV-18: 最後に消した mdgrid のビュー(表の `u` で戻す)。
    pub(crate) view_trash: Option<super::view_tabs::Trash>,
    /// ノートの作成・削除の、取り消せる手とやり直せる手(note_trash.rs)。
    pub(crate) note_undo: Vec<super::note_trash::NoteOp>,
    pub(crate) note_redo: Vec<super::note_trash::NoteOp>,
    /// 画面の行(見出しとノートの行)。`row`・`top` はこの添字。グループが無ければ rows と同じ並び。
    pub(crate) slots: Vec<Slot>,
    /// 未対応の列・並べ替えの説明(BV-7)。
    pub(crate) notes: Vec<String>,
    /// 組み立てた表から決めた値(足した列・集計・見出し・ノートの欄の前置き・列の型。grid.rs の Built)。
    pub(crate) built: super::grid::Built,
    /// 開けないビューの理由(BV-7・SC-8)。
    pub(crate) view_error: Option<String>,
    /// 表の列の順(列の id)。表の側が持ち、新しい列は右に足す。
    pub(crate) cols: Vec<String>,
    /// 列の型(CV-4 の寄せ・CV-2 の `!`)。cols と同じ並び。
    pub(crate) kinds: Vec<Kind>,
    /// 手で決めた列の幅(SR-3・NV-4)。
    pub(crate) widths: HashMap<String, usize>,
    /// 選んだ行と列(slots・cols の添字)。
    pub(crate) row: usize,
    pub(crate) col: usize,
    /// 見えている先頭の行と、横のスクロールの先頭の列(SR-3)。
    pub(crate) top: usize,
    pub(crate) left: usize,
    pub(crate) message: Option<String>,
    /// ノートを外から読み直した回数(札の列の判定を使い回すかの目印。SR-35)。
    pub(crate) data_gen: u64,
    /// BV-16: 読み込みの途中で次に組み直す、読んだノートの数。
    pub(crate) next_refresh: usize,
    pub(crate) progress: Progress,
    pub(crate) cancelled: bool,
    /// 前置きのキー(`g`)。
    pub(crate) prefix: Option<String>,
    pub(crate) color: ColorMode,
    /// 絵文字を出さない(`TERM=dumb`。SR-10)。描画の終わりで値の中の絵文字を `?` に置き換える。
    pub(crate) no_emoji: bool,
    /// cell-view.url-full-target: この描画で URL を見せた所(描いたあとに OSC 8 で包む。hyperlink.rs)。
    pub(crate) url_spots: super::hyperlink::Links,
    /// SR-35: セルの部品(`look.cells`・`[look.columns]`)。
    pub(crate) cells: mdgrid::cells::Cells,
    /// East Asian Ambiguous を幅2で数える(CV-6)。
    pub(crate) ambiguous_wide: bool,
    /// SR-33: 色を使うときも今までの見た目(`look.mode = "classic"`)。
    pub(crate) look_classic: bool,
    /// SR-36: 部品の形(`look.preset`・`[look.style]`)。
    pub(crate) style: mdgrid::style::Style,
    /// SR-36: 丸い札の端を Nerd Font の字で描いてよい(`terminal.nerd_font` を端末の名前で決めたもの)。
    pub(crate) nerd_font: bool,
    /// SR-45: アイコン用のフォントの記号を使う(`terminal.nerd_icons`)。
    pub(crate) nerd_icons: bool,
    /// resume.herdr-config-off: Herdr の窓で開き直す命令を伝える(`terminal.herdr`)。
    pub(crate) herdr: bool,
    /// SR-44: 範囲ごとの層と決まった値(ui/profile.rs)。
    pub(crate) prof: super::profile::Prof,
    /// SR-40・SR-41: 色の上書き。
    pub(crate) colors: mdgrid::colors::Colors,
    /// 式の今日(日数)と今(UNIX 秒)。
    pub(crate) today: i64,
    pub(crate) now: i64,
    /// 端末の大きさ(最下行と右端の1桁を含む)。
    pub(crate) size: (u16, u16),
    /// 編集のモードの入力ボックス。
    pub(crate) input: Option<Input>,
    /// リストの選択(CE-16・CE-17)。
    pub(crate) pick: Option<super::listpick::Pick>,
    /// 保存の確認のモードの差分。
    pub(crate) review: Option<Review>,
    /// 終了の確認で「保存する」を選んだ(全部書けたら終わる)。
    pub(crate) quit_after_save: bool,
    /// キーの表(SR-4)。既定は keymap::BINDINGS の写し。振り分け・下の帯・ヘルプ・パレットはこれを引く。
    pub(crate) keys: Vec<Binding>,
    /// keyboard.base-new-actions: `[keys] base` の版より後に足した動作で、キーが `base` の版の割り当てとぶつかって
    /// 付かないもの。キーでは引かず、パレットとヘルプに出す。
    pub(crate) keyless: Vec<Binding>,
    /// keyboard.changes-notice: 既定のキーの変更の知らせ・一覧の窓(key_notice.rs)。
    pub(crate) key_changes: Option<super::key_notice::KeyChanges>,
    /// keyboard.reach-every-mode の試験: 振り分けが受け取った動作(試験だけ)。`dry` なら受け取るだけで実行しない
    /// (キーごとに届く動作を、エディタやブラウザを開かずに確かめる)。
    #[cfg(test)]
    pub(crate) applied: Vec<Action>,
    #[cfg(test)]
    pub(crate) dry: bool,
    /// keyboard.changes-notice: 前に起動した版を書く置き場(main が見た目の状態の置き場を入れる。None なら読まず書かない)。
    pub version_dir: Option<std::path::PathBuf>,
    /// ヘルプ(SR-5)とパレット(SR-14)の状態。
    pub(crate) help: Option<HelpState>,
    pub(crate) palette: Option<PaletteState>,
    /// エディタで開くよう頼まれた行(SR-8)。端末を持つ main が `open_editor` で開く。
    pub(crate) editor_request: Option<RowId>,
    /// コピーの送り先(OUT-1)。試験では OS のクリップボードに書かないものに差し替わる。
    pub(crate) clipboard: Box<dyn Clipboard>,
    /// 列の境界のドラッグ(SR-3)。
    pub(crate) drag: Option<Drag>,
    /// ためた値が変わった(apply の終わりに表を組み立て直す。NV-12)。
    pub(crate) regrid: bool,
    /// 検索の語(NV-1)と、最後に移った一致の位置(画面の行, 0 はノートの名前・j + 1 は列 j)。
    pub(crate) search: Option<String>,
    pub(crate) search_at: Option<(usize, usize)>,
    /// 簡易の絞り込みの語(NV-2)。
    pub(crate) filter: Option<String>,
    /// 簡易の絞り込み・同じ値の絞り込み(NV-2・NV-8)の前の行の数(検索の欄の「N/M行」の M。NV-23)。
    pub(crate) unfiltered: usize,
    /// 表の見せ方の設定(`[display]`。SR-20・SR-21。範囲を重ねたもの)。ビューの設定の上書きは `settings.display`(display.rs)。
    pub(crate) display: mdgrid::display::Display,
    /// 同じ値の行だけに絞る条件(NV-8 の `,` は1つに置き換え、NV-9 の頻度表は重ねる。全部を満たす行だけ)と、
    /// 同じ値の行の強調(`*`)。
    pub(crate) same: Vec<super::nav::Same>,
    pub(crate) same_mark: Option<(String, String)>,
    /// NV-30: 問題(CV-9)のある行だけに絞る。
    pub(crate) only_problems: bool,
    /// navigation.filter-stack: 絞り込みの段(検索の語・同じ値・問題のある行だけ)の、戻す先の並び(古い順)と、
    /// 最後に段として数えた今の絞り込み。
    pub(crate) narrow_back: Vec<super::nav::Narrow>,
    pub(crate) narrow_settled: super::nav::Narrow,
    /// 名前の条件と式の絞り込み(condition・navigation.expr-filter。conds.rs)。
    pub(crate) cond: super::conds::CondState,
    /// 通知の欄(notice。notices.rs)。
    pub(crate) notice: super::notices::NoticeState,
    /// 新しく当たった行の知らせ(notify。notify.rs)。
    pub(crate) notify: super::notify::NotifyState,
    /// ルーチンの回を作る(routine。routine.rs)。
    pub(crate) routine: super::routine::RoutineState,
    /// ai.proposal-notice: 開いた表の行を指す AI の案。
    pub(crate) ai: super::proposals::AiProposals,
    /// ai.ask-run: 表から AI に頼む。
    pub(crate) ask: super::ai_ask::AskState,
    /// notice.open-note: エディタで開く連絡のノート(表の行でないもの)。
    pub(crate) editor_note: Option<std::path::PathBuf>,
    /// ワークスペースを横断して探す(navigation.across-*。across.rs)。
    pub(crate) across: super::across::AcrossState,
    /// 検索・簡易の絞り込みの入力(下の行)。
    pub(crate) prompt: Option<Prompt>,
    /// 一時的な並べ替え(列, 降順か)(NV-3。.base は変えない)。
    pub(crate) sort: Option<(String, bool)>,
    /// 隠した列(id, 隠したときの位置, 固定した列だったか)。後に隠したものが後ろ(NV-4)。
    pub(crate) hidden: Vec<(String, usize, bool)>,
    /// 左に固定する列の数(ノートの列のほかに。NV-4)。
    pub(crate) frozen: usize,
    /// 印を付けた行(NV-5)と、`v`・Shift+矢印の範囲の錨。
    pub(crate) marked: HashSet<RowId>,
    pub(crate) anchor: Option<RowId>,
    /// 値を直したので、保存か移動の操作まで元の位置に留める行(NV-12)と、そのうち本来の位置と違う行(印)。
    pub(crate) stay: HashSet<RowId>,
    pub(crate) held: HashSet<RowId>,
    /// 詳細の表示(NV-6)。
    pub(crate) detail: Option<Detail>,
    /// CE-3 の候補の上限(設定 `candidates`。既定 20)。
    pub(crate) candidates: usize,
    /// BV-9 の読み直しの間隔(設定 `poll_ms`。既定 1000)。
    pub(crate) poll_ms: u64,
    /// screen.editor-open-mode: ノートをエディタで開くやり方(設定の `editor_open`)。
    pub editor_open: mdgrid::config::EditorOpen,
    /// write-back.git-*: mdgrid が書いた・作ったノートのうち、まだ git に渡していないもの。
    pub(crate) git_pending: Vec<std::path::PathBuf>,
    /// 読むだけで開いた(`--readonly`。WB-15)。
    pub(crate) readonly: bool,
    /// 読むだけで表から外したキー(押したら「読むだけで開いている」と出す。WB-15)。
    pub(crate) locked: Vec<(Mode, &'static str)>,
    /// 見た目の状態の置き場と対象(SR-11・SR-12)。None なら読まず書かない。
    pub(crate) store: Option<super::startup::Store>,
    /// 読んだ見た目の状態(今のビュー)。列が表に現れたときに並びと隠す列を当てる(SR-12)。
    pub(crate) saved: mdgrid::config::ViewState,
    /// 今のビューに効いているビューの設定(NV-13〜NV-22)。
    pub(crate) settings: mdgrid::settings::Settings,
    /// ビューの設定の画面で編集している写し(反映するまで表には効かない。NV-13)。
    pub(crate) draft: Option<Draft>,
    /// 表の上の帯で選んだ項目(NV-22)。
    pub(crate) chip: usize,
    /// 日付の見せ方と打ち込みの形(設定 `date_format`。CE-22)と、カレンダーの週の始まり(CE-21)。
    pub(crate) date_format: DateFormat,
    pub(crate) week_start: WeekStart,
    /// mdgrid のビュー(BV-17〜BV-20): 定義・選んだもの・置き場と、書き出し・取り込みの入力。
    pub(crate) nv: super::native_views::Native,
    /// 新しいノート(CE-25〜CE-27。new_note.rs): 設定の決まりと、作っている途中の状態。
    pub(crate) note: super::new_note::NoteMaker,
    /// `--pick`(OUT-3)の状態(nav.rs の PickOut)。
    pub(crate) pick_out: super::nav::PickOut,
    /// その場の操作の一覧(SR-24。menu.rs)で選んでいる項目の添字。開いていなければ None。
    pub(crate) menu: Option<usize>,
    /// 列の値の頻度表(NV-9。freq.rs)。開いていなければ None。
    pub(crate) freq: Option<super::freq::Freq>,
    /// NV-24: 開いている並べ替えの窓。
    pub(crate) sorts_win: Option<super::sorts::SortWin>,
    /// WS-8: 開いている表の一覧の引き出し。
    pub(crate) drawer: Option<super::drawer::Drawer>,
    /// NV-29: 開いている絞り込みの窓。
    pub(crate) filter_win: Option<super::filters::FilterWin>,
    /// NV-23: 端末の地の色(OSC 11 で起動時に問い合わせた答え。試験からも与えられる)。分からなければ None で、
    /// テーマが画面の地を塗らないときは余白の端数を1行に切り上げる。
    pub(crate) term_bg: Option<[u8; 3]>,
    /// REL-8: 開いている画面の型のメニュー。
    pub(crate) screen_menu: Option<super::screen_menu::ScreenMenu>,
    /// CE-35: 開いている列の型の窓。
    pub(crate) type_menu: Option<super::type_menu::TypeMenu>,
    /// 画面のテーマ(SR-26・SR-27)。描き終えたバッファを ui/theme.rs が塗り替える。
    pub(crate) theme: Theme,
    /// 読み込みが終わったら選ぶノート(CLI-15。起動の引数に渡した `.md`)。終わりで一度だけ使う。
    pub select_after_load: Option<std::path::PathBuf>,
    /// CE-25: 読み込みが終わったら新しいノートの名前の欄を出す(関係マップの「+ 新規」で移ったとき)。
    pub new_note_after_load: bool,
    /// cell-edit.new-linked-note: 読み込みのあとに出す新しいノートの窓で、列(名前)に入れるリンクの行き先(実体のパス)。
    pub new_link_after_load: Option<(String, std::path::PathBuf)>,
    /// cell-edit.new-linked-note: 新しいノートを作るかやめたら戻る表と、そこで選ぶノート(実体のパス)。
    pub return_after_note: Option<(mdgrid::places::Place, std::path::PathBuf)>,
    /// BV-2: `.base` の上に `.obsidian/` が無く、根を `.base` のフォルダに推したときのその根。
    pub guessed_root: Option<std::path::PathBuf>,
    /// CLI-18・CLI-19: 登録した表(places.toml)。
    pub(crate) registered: Vec<mdgrid::places::Place>,
    /// WS-1: アプリの側のワークスペース(workspaces.toml)。
    pub(crate) workspaces: Vec<mdgrid::workspace::Workspace>,
    /// WS-3: 起動の `-w` で選んだワークスペースの名前(main が start の前に入れる)。
    pub workspace_choice: Option<String>,
    /// WS-6: 決めた範囲(無ければ登録した表を使う)。
    pub(crate) scope: Option<mdgrid::workspace::Scope>,
    /// WS-5: 検知のしかた(設定の workspace_detect)。範囲を決め直すときに使う。
    pub(crate) workspace_detect: Vec<mdgrid::workspace::Detect>,
    /// WS-2: ワークスペースを開いて移るとき、次の表で使うワークスペース(main が workspace_choice に渡す)。
    pub switch_workspace: Option<String>,
    /// 登録した表へ移るとき(CLI-19)は、-w で選んだワークスペースを引き継がない。
    pub switch_leave_workspace: bool,
    /// CLI-19: 終わったあとに開き直す表(一覧で選んだ。main が見る)。
    pub switch_to: Option<mdgrid::places::Place>,
    /// REL-4・REL-5: 開き直したあとに選ぶノート(実体のパス。main が select_after_load に渡す)。
    pub switch_select: Option<std::path::PathBuf>,
    /// CE-25: 関係マップの「+ 新規」で表を開き直したら、名前の欄を出す。
    pub switch_new_note: bool,
    /// cell-edit.new-linked-note: 移った表の新しいノートの窓で、列に入れるリンクの行き先(main が new_link_after_load に渡す)。
    pub switch_new_link: Option<(String, std::path::PathBuf)>,
    /// cell-edit.new-linked-note: 移った表で新しいノートを作るかやめたら戻る表とノート(main が return_after_note に渡す)。
    pub switch_return: Option<(mdgrid::places::Place, std::path::PathBuf)>,
    /// notice.jump: 移った表で入れる名前の条件。
    pub switch_cond: Option<String>,
    /// navigation.across-open: 移った表(パス)で検索の欄に入れる語。移る先と違う表では使わない。
    pub switch_search: Option<(std::path::PathBuf, String)>,
    /// リンクの行き先を解く表と、解いた結果(REL-1。relations.rs)。
    pub(crate) links: super::relations::Links,
    /// 関係マップ(REL-7。relmap.rs)。開いている間だけ。
    pub(crate) relmap: Option<super::relmap::RelMap>,
    /// TR-2: 印に書いた木の設定と警告の場所(`table[n].tree`)。無い・書き方が違う・階層の列が無いなら None。
    pub(crate) tree_spec: Option<(mdgrid::folder_tree::TreeSpec, String)>,
    /// 木の画面(TR-1。folder_tree.rs)。開いている間だけ。
    pub(crate) folder_tree: Option<super::folder_tree::FolderTree>,
    /// GA-1: 印に書いたガントの設定と、警告の場所(`table[n].gantt`)。
    pub(crate) gantt_spec: Option<(mdgrid::gantt::GanttSpec, String)>,
    /// GA-2: ガントの画面(開いている間だけ。gantt.rs)。
    pub(crate) gantt: Option<super::gantt::Gantt>,
    /// KB-1: 印に書いたカンバンの設定と、警告の場所(`table[n].kanban`)。
    pub(crate) kanban_spec: Option<(mdgrid::kanban::KanbanSpec, String)>,
    /// KB-2: カンバンの画面(開いている間だけ。kanban.rs)。
    pub(crate) kanban: Option<super::kanban::Kanban>,
    /// navigation.parent-child-config: 印に書いた親子の設定と、警告の場所(`table[n].children`。children.rs)。
    pub(crate) children_spec: Option<(mdgrid::tree::ChildrenSpec, String)>,
    /// base-view.table-sort: 印に書いた表の既定の並べ替えと、決まりごとの警告の場所(`table[n].sort[k]`。sorts.rs)。
    pub(crate) table_sort: mdgrid::workspace::TableSort,
    /// cell-edit.children-closed-by・cell-edit.children-reopen: 同じ children の `closed_by` と `on_reopen`。
    pub(crate) children_reopen: mdgrid::tree::ReopenSpec,
    /// cell-edit.children-reopen: on_reopen = "ask" で、子も戻すかを選ぶのを待っている直し(children.rs)。
    pub(crate) children_ask: Option<super::children::ReopenAsk>,
    /// CH-1: 印に書いたグラフの設定と、それぞれの警告の場所(`table[n].chart` か `table[n].chart[k]`)。
    pub(crate) chart_specs: Vec<(mdgrid::chart::ChartSpec, String)>,
    /// CH-2: グラフの画面(開いている間だけ。chart.rs)。
    pub(crate) chart: Option<super::chart::Chart>,
    /// 画面の型の設定の列を確かめたか(列が出そろったときに1回。screens.rs の `check_screen_columns`)。
    pub(crate) columns_checked: bool,
    /// TR-5: URL を開く口(試験では差し替える)。
    pub(crate) opener: Box<dyn super::external::Opener>,
    /// screen.vim-*: vim モード(設定の `[keys]` の `vim`)の状態と、写した値・直前に入れた値(vim.rs)。
    pub(crate) vim: super::vim::Vim,
    /// cli.session-*: 開いたセッションと、読み終えたら確かめる列(sessions.rs)。
    pub(crate) session: super::sessions::SessionState,
    /// workspace.switch-*: 開いている切り替えの一覧(switch.rs)。
    pub(crate) switcher: Option<super::switch::Switcher>,
    /// workspace.switch-origin・workspace.switch-target: この起動で見た表と、最初に開いた所(main が次の App に渡す)。
    pub visits: super::switch::Visits,
    /// workspace.favorite-mark: お気に入り(workspaces.toml の favorites を書いたままの文字。切り替えの一覧の入れる行と、ヘッダーの切り替えのボタンに使う)。
    pub(crate) favorites: Vec<String>,
    /// stack.*: 縦に並べた表(選んでいる表の App だけが持つ。stack.rs)。
    pub(crate) stack: Option<Box<super::stack::Stack>>,
    /// relations.rename-links: ノートの名前を変えたときに、リンクの書き換えをためたほかの表(表の名前と読み込み口)。
    /// 保存と差分の確認で並べた表と同じく扱い(`save_parts`)、ためた変更が無くなったら手放す。
    pub(crate) link_srcs: Vec<(String, Box<dyn mdgrid::source::Source>)>,
    /// stack.*: 並べた表の1つ(並べた画面では、区画の中で描く)。
    pub(crate) stacked: bool,
    /// stack.add・stack.page-open: 画面を抜けて main に頼むこと(表を開いて並べる・ページを開く)。
    pub stack_request: Option<super::stack::StackRequest>,
    /// stack.add・stack.page-open: 範囲の表を選んで開いたときの、その表の名前(見出しとページに使う)。
    pub place_name: Option<String>,
    /// stack.page-store: 今の範囲のページと、その置き場(範囲がワークスペースのときだけ)。
    pub(crate) pages: Vec<mdgrid::page::Page>,
    pub(crate) page_home: Option<mdgrid::workspace::PageHome>,
    pub quit: bool,
}

/// 読み込みの途中で最初に組み直すまでの、読んだノートの数(BV-16)。
const LOAD_FIRST: usize = 200;

impl App {
    pub fn new(src: Box<dyn Source>, color: ColorMode) -> App {
        let (today, now) = today_now(|k| std::env::var(k).ok());
        let mut app = App {
            src,
            changes: Changes::new(),
            mode: Mode::Table,
            base: None,
            rows: Vec::new(),
            groups: Vec::new(),
            folded: HashSet::new(),
            tree: HashMap::default(),
            tree_folded: HashSet::new(),
            tree_ghosts: HashMap::default(),
            tree_lift: HashMap::default(),
            ghost_slots: HashMap::default(),
            wbs_num: HashMap::default(),
            wbs_pct: HashMap::default(),
            view_trash: None,
            note_undo: Vec::new(),
            note_redo: Vec::new(),
            slots: Vec::new(),
            notes: Vec::new(),
            view_error: None,
            built: Default::default(),
            cols: Vec::new(),
            kinds: Vec::new(),
            widths: HashMap::new(),
            row: 0,
            col: 0,
            top: 0,
            left: 0,
            message: None,
            progress: Progress {
                loaded: 0,
                total: None,
                done: false,
            },
            cancelled: false,
            prefix: None,
            color,
            no_emoji: false,
            url_spots: super::hyperlink::Links::default(),
            ambiguous_wide: false,
            next_refresh: 0,
            data_gen: 0,
            cells: mdgrid::cells::Cells::default(),
            look_classic: false,
            style: Default::default(),
            nerd_font: false,
            nerd_icons: false,
            herdr: true,
            prof: Default::default(),
            colors: Default::default(),
            today,
            now,
            size: (80, 24),
            input: None,
            pick: None,
            review: None,
            quit_after_save: false,
            keys: keymap::BINDINGS.to_vec(),
            keyless: Vec::new(),
            key_changes: None,
            version_dir: None,
            #[cfg(test)]
            applied: Vec::new(),
            #[cfg(test)]
            dry: false,
            help: None,
            palette: None,
            editor_request: None,
            clipboard: super::external::default_clipboard(),
            drag: None,
            regrid: false,
            search: None,
            search_at: None,
            filter: None,
            unfiltered: 0,
            display: Default::default(),
            same: Vec::new(),
            same_mark: None,
            only_problems: false,
            narrow_back: Vec::new(),
            narrow_settled: Default::default(),
            cond: Default::default(),
            notice: Default::default(),
            notify: Default::default(),
            routine: Default::default(),
            ai: Default::default(),
            ask: Default::default(),
            editor_note: None,
            across: Default::default(),
            prompt: None,
            sort: None,
            hidden: Vec::new(),
            frozen: 0,
            marked: HashSet::new(),
            anchor: None,
            stay: HashSet::new(),
            held: HashSet::new(),
            detail: None,
            candidates: 20,
            poll_ms: 1000,
            editor_open: mdgrid::config::EditorOpen::Here,
            git_pending: Vec::new(),
            readonly: false,
            locked: Vec::new(),
            store: None,
            saved: Default::default(),
            settings: Default::default(),
            draft: None,
            chip: 0,
            date_format: DateFormat::iso(),
            week_start: WeekStart::Sun,
            nv: Default::default(),
            note: Default::default(),
            pick_out: Default::default(),
            menu: None,
            freq: None,
            sorts_win: None,
            drawer: None,
            filter_win: None,
            term_bg: None,
            screen_menu: None,
            type_menu: None,
            theme: Theme::Default,
            select_after_load: None,
            new_note_after_load: false,
            new_link_after_load: None,
            return_after_note: None,
            guessed_root: None,
            registered: Vec::new(),
            workspaces: Vec::new(),
            workspace_choice: None,
            scope: None,
            workspace_detect: vec![mdgrid::workspace::Detect::Vault],
            switch_workspace: None,
            switch_leave_workspace: false,
            switch_to: None,
            switch_select: None,
            switch_new_note: false,
            switch_new_link: None,
            switch_return: None,
            switch_cond: None,
            switch_search: None,
            links: Default::default(),
            relmap: None,
            tree_spec: None,
            folder_tree: None,
            gantt_spec: None,
            gantt: None,
            kanban_spec: None,
            kanban: None,
            children_spec: None,
            table_sort: mdgrid::workspace::TableSort::default(),
            children_reopen: mdgrid::tree::ReopenSpec::default(),
            children_ask: None,
            chart_specs: Vec::new(),
            chart: None,
            columns_checked: false,
            opener: super::external::default_opener(),
            vim: Default::default(),
            session: Default::default(),
            switcher: None,
            visits: Default::default(),
            favorites: Vec::new(),
            stack: None,
            link_srcs: Vec::new(),
            stacked: false,
            stack_request: None,
            place_name: None,
            pages: Vec::new(),
            page_home: None,
            quit: false,
        };
        // CE-25: 作る場所の既定は読み込み口が開いたフォルダ(起動の設定 `start` が対象から決め直す)。
        app.note.places = app
            .src
            .folders()
            .into_iter()
            .filter(|d| d.is_dir())
            .collect();
        app.refresh();
        app
    }

    /// 設定を当てる(CLI-3): アプリ全体の項目(`[terminal]`・`poll_ms`・`[workspace]`・キーの割り当て直し(SR-13))と、
    /// 全体の層(config.toml と、あれば ui.toml。SR-44)を重ねた表のプロファイル。キーの警告の文を返す。
    pub fn configure(&mut self, c: &Config) -> Vec<String> {
        self.ambiguous_wide = c.terminal.ambiguous_wide;
        self.prof.nerd = self.prof.ui.nerd_font.unwrap_or(c.terminal.nerd_font);
        self.nerd_font = self.prof.nerd.resolve(self.prof.term_program.as_deref());
        self.nerd_icons = c.terminal.nerd_icons;
        self.herdr = c.terminal.herdr;
        self.workspace_detect.clone_from(&c.workspace_detect);
        self.poll_ms = c.poll_ms;
        self.editor_open = c.editor_open;
        if !c.terminal.color {
            self.color = ColorMode::None;
        }
        self.prof.config = c.clone();
        self.prof.scope.clear();
        let mut warnings = self.apply_profile();
        // keyboard.base-version: `[keys] base` の版の既定のキー(読めない・新しすぎる版は警告して今の版の既定)。
        let base = c.keys_base.as_deref().and_then(|text| {
            let (v, warn) = super::key_ledger::resolve_base(text);
            warnings.extend(warn);
            v
        });
        // screen.vim-setting: vim モードのキーは、設定で入れたときだけ表に足す(割り当て直しより先。screen.vim-remap)。
        self.vim.on = c.vim;
        self.keyless.clear();
        if let Some(v) = base {
            let d = super::key_ledger::defaults_for(v, c.vim);
            self.keyless = d.keyless;
            self.keys = d.keys;
        } else {
            self.keys = keymap::BINDINGS.to_vec();
            if c.vim {
                self.keys.extend(keymap::VIM_BINDINGS.iter().cloned());
            }
        }
        // keyboard.config-wins: 設定の `[keys.<モード>]` は、base の版の既定と今の版の既定より先に効く。
        warnings.extend(keymap::rebind(&mut self.keys, &c.keys));
        warnings.extend(self.configure_conditions(c.conditions.clone()));
        // notice.columns-present・notify.columns-present: ほかの表は、その表の印を全体の設定の条件に重ね直して数える。
        self.cond.global = c
            .ledger
            .as_ref()
            .map_or_else(|| c.conditions.clone(), |l| l.global.clone());
        self.configure_notices(c.notices.clone());
        self.configure_notify(c.notify.clone());
        // navigation.across-option: 横断の検索は設定で入れたときだけ。
        self.across.on = c.search_across;
        // ai.ask-command: AI に頼むコマンド(全体の設定にだけ書ける)。
        self.ask.command.clone_from(&c.ask_command);
        self.scroll_into_view();
        warnings
    }

    /// 表を移る予約を全部捨てる(保存の確かめから戻ったとき・終了のとき。CLI-19・WS-8)。移った先で当てる
    /// 名前の条件(notice.jump)と横断の検索の語(navigation.across-open)も捨てる。
    pub(crate) fn drop_switch(&mut self) {
        self.switch_to = None;
        self.switch_select = None;
        self.switch_new_note = false;
        self.switch_new_link = None;
        self.switch_return = None;
        self.switch_workspace = None;
        self.switch_leave_workspace = false;
        self.switch_search = None;
        self.switch_cond = None;
        // stack.page-open・stack.add: 開こうとした表やページも開かない。
        self.stack_request = None;
    }

    /// 外での変化を見る間隔(BV-9。設定 `poll_ms`)。
    pub fn poll_interval(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.poll_ms.max(1))
    }

    pub fn loaded(&self) -> bool {
        // stack.add: 並べた表は、どれも読み終えるまで読み込みを進める。
        self.progress.done && self.stack_loaded()
    }

    /// 読み込みを少し進める(BV-16)。描画のたびに呼ぶ。
    pub fn load_step(&mut self, budget: usize) {
        self.stack_load_step(budget);
        if self.progress.done {
            return;
        }
        let before = self.progress.loaded;
        // SR-3: 読み込みの途中で先頭から動かしていなければ、組み直しても先頭に置く(最初に読んだノートを追うと、
        // 並べ替えで表の途中に流れる)。
        let at_top = self.row == 0 && self.top == 0;
        self.progress = self.src.load(budget);
        // BV-16: 読み込みの途中の組み立て直しは、読んだ数が倍になるごと(全部を毎回組み直すと、
        // 1万を超えるノートでは読み込みより組み立て直しが重くなる)。読み終えたら必ず組み直す。
        let due = self.progress.loaded >= self.next_refresh;
        if (self.progress.loaded != before && due) || self.progress.done {
            self.next_refresh = (self.progress.loaded * 2).max(LOAD_FIRST);
            self.refresh();
            if at_top && (self.row != 0 || self.top != 0) {
                self.row = 0;
                self.top = 0;
                self.scroll_into_view();
            }
        }
        if self.progress.done {
            // TR-2・GA-1・KB-1: 画面の型の設定の列を確かめる(列は読み終えてから分かる。行の無い表では、行が
            // できてから。設定を外した型の画面は閉じる)。
            self.check_screen_columns();
            // 読み込みの途中で開いた画面を、出そろった行で組み直す。
            self.rebuild_tree();
            self.rebuild_gantt();
            self.rebuild_kanban();
            self.rebuild_chart();
            self.select_pending();
            // ai.proposal-notice: 行が出そろったら、開いた表の行を指す案を数える。
            self.refresh_proposals(true);
            // notice.refresh: 今の表の行が出そろったら、通知の欄を数え直す。
            self.notice.dirty = true;
            // BV-2: 推した根で0行なら、探した場所を一度出す(黙って空の表にしない)。
            if let Some(root) = self.guessed_root.take() {
                if self.rows.is_empty() && self.message.is_none() {
                    self.message = Some(Msg::VaultRootGuessed.fill(&[&root.display()]));
                }
            }
        }
    }

    /// CLI-15: 読み込みが終わったら(行が揃って並びが決まってから)、起動の引数に渡したノートの行を選ぶ。
    /// 途中で選ぶと並べ替えで行が動いて画面が跳ねるので、終わりで一度だけ。見えない・無いなら何もしない。
    fn select_pending(&mut self) {
        if let Some(path) = self.select_after_load.take() {
            self.select_note(&path);
        }
        // CE-25: 関係マップの「+ 新規」で移った表は、行と列が揃ってビューも決まってから名前の欄を出す。
        if std::mem::take(&mut self.new_note_after_load) {
            self.start_new_note();
            // cell-edit.new-linked-note: 元の行の `c` で移ってきたら、その列に元の行へのリンクを入れる。
            if let Some((col, target)) = self.new_link_after_load.take() {
                self.prefill_link(&col, &target);
            }
        }
        // 窓を開けなかったら(読むだけ・作る場所が無い)、すぐ元の表へ戻る。
        if self.note.flow.is_none() {
            self.return_from_note();
        }
        // cli.session-content-columns-first: セッションの列のうち今の表に無いものを知らせる(列が出そろってから)。
        self.check_session_columns();
    }

    /// ノート(パス)の行を選ぶ。見えない・無いなら何もしないで偽(CLI-15・REL-4)。
    pub(crate) fn select_note(&mut self, path: &std::path::Path) -> bool {
        let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let id = RowId(real.to_string_lossy().into_owned());
        let at = self
            .rows
            .iter()
            .position(|r| *r == id)
            .and_then(|r| self.slots.iter().position(|s| *s == Slot::Row(r)));
        match at {
            Some(i) => {
                self.row = i;
                self.scroll_into_view();
                true
            }
            None => false,
        }
    }

    /// 外での変化を見る(BV-9)。ためた変更のある行には印を付け(WB-16)、選んだ行は保つ(BV-10)。
    /// 編集中は見ない(列や行が消えて入力ボックスが別のセルに移らないように)。入力を閉じたあとの poll で当てる。
    pub fn poll(&mut self) {
        // stack.shared-pending: 並べたほかの表の外の変化も、1つのためた変更に印を付ける。
        self.stack_poll();
        if matches!(self.mode, Mode::Edit | Mode::ListPick) {
            return;
        }
        // notice.refresh: 日付が変わったら、今日を進めて組み直し、通知の欄を数え直す。
        let (today, now) = mdgrid::clock::today_now(|k| std::env::var(k).ok());
        if today != self.today {
            self.today = today;
            self.now = now;
            self.refresh();
            self.notice_refresh();
        }
        // ai.ask-proposal: AI の答えが来ていれば案にする。
        self.poll_ai_ask();
        // ai.proposal-notice: 同期で届いた案を数え直す(置き場が変わったときだけ読む)。
        self.refresh_proposals(false);
        let changed = self.src.changed();
        if !changed.is_empty() {
            // notice.refresh: 外の変更を読んだら数え直す。
            self.notice.dirty = true;
            // REL-1: 外で変わったら、リンクの行き先を解き直す。
            self.links.invalidate();
            self.changes.note_external(&changed);
            // WB-17: 外で、ためた値と同じ値に直されたセルは外す。
            self.changes.drop_same(self.src.as_ref(), &changed);
            self.refresh();
            // TR-2・GA-1・KB-1: 行の無かった表に外でノートができたら、画面の型の設定の列を確かめる。
            self.check_screen_columns();
            // TR-1: 木の画面を開いていれば、今のビューを通った行で組み直す。
            self.rebuild_tree();
            // GA-5: ガントの画面を開いていれば組み直す。
            self.rebuild_gantt();
            // KB-5: カンバンの画面を開いていれば組み直す。
            self.rebuild_kanban();
            // CH-8: グラフの画面を開いていれば数え直す。
            self.rebuild_chart();
            if self.review.is_some() {
                self.reopen_review_keeping_overlay();
            }
        }
    }

    pub fn resize(&mut self, w: u16, h: u16) {
        // stack.limit・stack.resize: 並べた表は、区画ごとの大きさにする(stack.rs)。
        if self.stack.is_some() {
            return self.stack_resize(w, h);
        }
        self.resize_to(w, h);
    }

    /// 自分の画面の大きさにする(並べた表では、区画の大きさか画面いっぱい)。
    pub(crate) fn resize_to(&mut self, w: u16, h: u16) {
        if self.size != (w, h) {
            self.size = (w, h);
            self.scroll_into_view();
            // SR-24: 一覧を開いたまま窓が入らなくなったら閉じ、開くときと同じ理由を出す(menu.rs)。
            self.close_menu_if_no_room();
            // NV-9: 頻度表も同じ(freq.rs)。
            self.close_freq_if_no_room();
        }
    }

    /// 表の中の行の数(画面の大きさから)。
    pub(crate) fn data_height(&self) -> usize {
        // NV-23・NV-16: 検索の欄と設定の帯が出ていれば、その分だけ表は下がる。タブを隠せば1行広い(SR-20)。
        view::table_height(self, self.size.1.saturating_sub(1) as usize)
    }

    /// 選んだセルが見えるように縦と横を流す(SR-3)。
    pub(crate) fn scroll_into_view(&mut self) {
        let h = self.data_height().max(1);
        if self.row < self.top {
            self.top = self.row;
        } else if self.row >= self.top + h {
            self.top = self.row + 1 - h;
        }
        self.top = self.top.min(self.slots.len().saturating_sub(1));
        // 固定した列(NV-4)は流さない。流すのはその右から。選んだ列と収まらない固定は、
        // 画面の上では一時的に減らす(`Layout.frozen`。選んだ列をいつも見せる)。
        self.frozen = self.frozen.min(self.cols.len());
        let lay = view::layout(self);
        let fz = lay.frozen;
        self.left = self.left.max(fz);
        if self.col >= fz && self.col < self.left {
            self.left = self.col;
        }
        while self.left < self.col && !lay.fits(self.left, self.col) {
            self.left += 1;
        }
        self.left = self
            .left
            .min(self.cols.len().saturating_sub(1))
            .max(fz.min(self.cols.len().saturating_sub(1)));
        // CV-8: 伸ばした行は、高さ全部が見えるまで流す(列を決めたあとで、見える列の高さで数える)。
        // top が変わると列の幅を測る行も変わり、行の高さが変わりうるので、決まるまで測り直す(数回で止める)。
        if super::rows::extra(self) > 0 {
            for _ in 0..4 {
                let t = super::rows::top_for(self);
                if t == self.top {
                    break;
                }
                self.top = t;
            }
        }
    }

    /// 選んだセル(ノートの行と列)。見出しの行では None。
    pub(crate) fn selected(&self) -> Option<(RowId, String)> {
        Some((self.cur_row()?, self.cols.get(self.col)?.clone()))
    }

    /// キーを受け取り、キーの表で意図に直して `apply` に渡す(SR-4)。
    pub fn key(&mut self, ev: KeyEvent) {
        if ev.kind == KeyEventKind::Release {
            return;
        }
        let Some(name) = keymap::key_name(&ev) else {
            return;
        };
        // screen.vim-*: vim モードの入力の欄(挿入・ノーマルのモード)と、表の範囲の `d`(vim.rs)。
        if self.vim_key(&ev, &name) {
            return;
        }
        if self.mode.takes_text() {
            // 表にあるキーは動作に、無い文字は入力に(全角のまま入れる。SR-17 の読み替えは表のモードだけ)。
            let found = keymap::lookup(&self.keys, self.mode, &name).or_else(|| {
                keymap::unshifted(&name).and_then(|n| keymap::lookup(&self.keys, self.mode, &n))
            });
            if let Some(a) = found {
                self.apply(a);
            } else if let KeyCode::Char(c) = ev.code {
                if !ev
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                {
                    match self.mode {
                        Mode::Palette => self.palette_insert(c),
                        Mode::Search | Mode::Filter => self.prompt_insert(c),
                        Mode::SettingsText => self.settings_insert(c),
                        Mode::FilterText => self.filter_insert(c),
                        Mode::ListPick => self.list_pick_insert(c),
                        // CE-25: 作る場所を選ぶ欄では文字を受けない(自由入力に切り替えない)。
                        Mode::Edit if self.note_choosing() => {}
                        _ => self.insert(c),
                    }
                }
            }
            return;
        }
        if let Some(p) = self.prefix.take() {
            let seq = format!("{p} {name}");
            if self.dispatch(seq) {
                return;
            }
            // SR-25: 前置きのあとの Esc は前置きを取り消すだけ(選択の解除や一覧を閉じることはしない)。
            if name == "Esc" {
                return;
            }
            // 前置きのあとの表に無いキーは、前置きを捨ててそのキーだけで引き直す。
        }
        let plain = keymap::unshifted(&name);
        if !self.dispatch(name) {
            // Shift+←→ を割り当てていないモードでは ←→ と同じ(CE-23 より前の扱い)。
            if let Some(n) = plain {
                self.dispatch(n);
            }
        }
    }

    /// キーの名前を表で引いて振り分ける。前置きか動作が見つかれば true。
    fn dispatch(&mut self, name: String) -> bool {
        if keymap::is_prefix(&self.keys, self.mode, &name) {
            self.prefix = Some(name);
            return true;
        }
        match keymap::lookup(&self.keys, self.mode, &name) {
            Some(a) => {
                self.apply(a);
                true
            }
            None if self
                .locked
                .iter()
                .any(|(m, k)| *m == self.mode && *k == name) =>
            {
                self.message = Some(super::startup::READONLY.into());
                true
            }
            // SR-24: 一覧の上では、一覧のキーでなければ表のモードのキーとして読む(menu.rs)。
            None if self.mode == Mode::Menu => self.menu_key(&name),
            // WS-8: 引き出しは、表で開いたキー(割り当て直したものも)でも閉じる。
            None if self.mode == Mode::Drawer
                && keymap::lookup(&self.keys, Mode::Table, &name) == Some(Action::WsDrawer) =>
            {
                self.close_drawer();
                true
            }
            // workspace.switch-open: 切り替えの一覧は、開いたキー(割り当て直したものも)でも閉じる。
            None if self.mode == Mode::Switch
                && keymap::lookup(&self.keys, self.screen().mode(), &name)
                    == Some(Action::WsSwitch) =>
            {
                self.close_switcher();
                true
            }
            None => false,
        }
    }

    /// 意図を受けて状態を変える(振り分け)。
    pub fn apply(&mut self, action: Action) {
        #[cfg(test)]
        {
            self.applied.push(action);
            if self.dry {
                return;
            }
        }
        self.message = None;
        // SC-17: 行がノートでない表(CSV など)では、ノートだけの動作を理由を出して断る。
        if matches!(self.mode, Mode::Table | Mode::Detail | Mode::Menu)
            && !self.src.notes()
            && Action::NOTE_ONLY.contains(&action)
        {
            self.message = Some(Msg::CsvNoteOnly.text().into());
            return;
        }
        // workspace.switch-open・workspace.favorite-mark: どの画面の型からでも(パレットから選んだときも)、
        // 画面を閉じずに切り替えの一覧を開く・今のワークスペースをお気に入りにする。
        if super::screens::Screen::of_mode(self.mode).is_some() {
            match action {
                Action::WsSwitch => return self.open_switcher(),
                Action::WsFavorite => return self.favorite_current(),
                // keyboard.changes-notice: 既定のキーの変更の一覧(パレットから。どの画面の型の上にも開く)。
                Action::KeyChanges => return self.open_key_changes(),
                // keyboard.reach-every-mode: 画面の型のメニュー(ヘッダーのボタンと同じ)。
                Action::ScreenMenu => return self.open_screen_menu(),
                // keyboard.mouse-has-key: 表でない画面の型の、パンくずの表の名前とヘッダーの設定のボタンと同じ
                // (表の画面に戻ってから引き出し・ビューの設定を開く)。
                Action::WsDrawer if self.mode != Mode::Table => {
                    self.close_screen();
                    return self.open_drawer();
                }
                Action::ViewSettings if self.mode != Mode::Table => {
                    self.close_screen();
                    return self.apply(Action::ViewSettings);
                }
                _ => {}
            }
        }
        // keyboard.mouse-has-key: 引き出しと切り替えの一覧のあいだは、パンくずのクリックと同じくキーでも行き来する。
        match (self.mode, action) {
            (Mode::Drawer, Action::WsSwitch) => {
                self.close_drawer();
                return self.open_switcher();
            }
            (Mode::Switch, Action::WsDrawer) => {
                self.close_switcher();
                return self.open_drawer();
            }
            _ => {}
        }
        // keyboard.help-key-shown: 文字を打たない窓(操作の一覧・頻度表・並べ替え・引き出し・絞り込み・画面の型・列の型・
        // 切り替え)からもヘルプを開く(閉じると窓に戻る)。
        if action == Action::Help
            && matches!(
                self.mode,
                Mode::Menu
                    | Mode::Freq
                    | Mode::Sorts
                    | Mode::Drawer
                    | Mode::FilterWin
                    | Mode::ScreenMenu
                    | Mode::ColumnType
                    | Mode::Switch
            )
        {
            return self.open_help();
        }
        // stack.*: 縦に並べる動作(表の画面と、パレットを開いた元の画面の型から。stack.rs)。
        let stacked =
            super::screens::Screen::of_mode(self.mode).is_some() && self.stack_action(action);
        match self.mode {
            _ if stacked => {}
            Mode::Help => return self.help_action(action),
            Mode::Palette => return self.palette_action(action),
            Mode::Search | Mode::Filter => self.prompt_action(action),
            Mode::Detail => self.detail_action(action),
            Mode::Edit => {
                // CE-21: 日付の入力のカレンダーの操作(calendar.rs)が先。
                // CE-23・CE-24: 月・年のキーは、カレンダーが出ていなければ ←→・↑↓ と同じ。
                let action = self.calendar_fallback(action);
                // CE-25・CE-26: 新しいノートの入力の確定と取りやめ(new_note.rs)が先。
                if !self.new_note_input_action(action)
                    && !self.detail_input_action(action)
                    && !self.builder_action(action)
                    && !self.calendar_action(action)
                {
                    self.input_action(action);
                }
                self.calendar_follow();
                self.builder_follow();
            }
            Mode::Confirm | Mode::Quit => self.review_action(action),
            Mode::Settings | Mode::SettingsText => self.settings_action(action),
            Mode::Chips => self.chips_action(action),
            Mode::Notice => self.notice_action(action),
            Mode::ListPick => {
                if !self.new_note_pick_action(action) {
                    self.list_pick_action(action);
                }
            }
            Mode::Menu => self.menu_action(action),
            Mode::Freq => self.freq_action(action),
            Mode::Sorts => self.sorts_action(action),
            Mode::Drawer => self.drawer_action(action),
            Mode::ScreenMenu => self.screen_menu_action(action),
            Mode::ColumnType => self.type_menu_action(action),
            Mode::FilterWin | Mode::FilterText => self.filters_action(action),
            Mode::Relations => self.relmap_action(action),
            Mode::Tree => self.tree_action(action),
            Mode::Gantt => self.gantt_action(action),
            Mode::Kanban => self.kanban_action(action),
            Mode::Chart => self.chart_action(action),
            Mode::Switch => self.switcher_action(action),
            Mode::KeyChanges => self.key_changes_action(action),
            Mode::Table => self.table_action(action),
            // 入力の欄のノーマルのモードのキーは vim.rs が引いて当てる(`App::mode` にはならない)。
            Mode::InputNormal => {}
        }
        if std::mem::take(&mut self.regrid) {
            self.refresh();
            // KB-4: カンバンの画面では、札を動かした・取り消したあとに組み直す(札は動かした先のレーンで選んだまま)。
            self.rebuild_kanban();
            // tree.move-row-pending・tree.reorder-renumber: 木の画面でも、移した・並べ替えた・取り消したあとに組み直す。
            self.rebuild_tree();
        }
        // navigation.filter-stack: 動作で絞り込みが変わったら1段に数える。
        self.track_narrow();
        // TR-2・GA-1・KB-1: 行の無かった表に行ができたら(新しいノートを作ったあとなど)、画面の型の設定の列を
        // 確かめる。動作の知らせのあとに警告を足すので、知らせに上書きされない。
        self.check_screen_columns();
        self.scroll_into_view();
        // SR-12: 終わるときに見た目の状態を書く(stack.*: 並べたほかの表も)。
        if self.quit {
            self.persist_state();
            self.stack_persist();
        }
    }

    /// 表のモードの動作。行を移ったら、直した行を留めるのをやめて組み立て直す(NV-12)。
    fn table_action(&mut self, action: Action) {
        let before = self.row;
        self.table_action_inner(action);
        // SR-30: 見出しの上の空きには止まらず、動いた向きにもう1つ進む。
        self.step_off_gap(if self.row < before { -1 } else { 1 });
        if self.row != before {
            self.moved();
        }
    }

    /// 移動の操作のあと(NV-12): 留めていた行を本来の位置へ。選んだ行は鍵で保つ。
    pub(crate) fn moved(&mut self) {
        if !self.stay.is_empty() {
            self.stay.clear();
            self.regrid = true;
        }
    }

    fn table_action_inner(&mut self, action: Action) {
        // OUT-3: `--pick` の Enter(見出しの行では開閉のまま)と Esc の取りやめ(nav.rs)。
        if self.pick_out.choosing && self.choose_action(action) {
            return;
        }
        // WB-15: 読むだけでは、編集・空にする・取り消し・保存をしない(見出しの行の開閉は効く)。
        if self.readonly
            && (matches!(
                action,
                Action::Clear | Action::Save | Action::Undo | Action::Redo
            ) || (action == Action::Edit && self.cur_head().is_none()))
        {
            self.message = Some(super::startup::READONLY.into());
            return;
        }
        if self.nav_action(action) || self.column_action(action) {
            return;
        }
        let last_row = self.slots.len().saturating_sub(1);
        let last_col = self.cols.len().saturating_sub(1);
        // CV-8: ページ送りは伸ばした行の高さで数える。
        let page = super::rows::page(self);
        match action {
            Action::Up => self.row = self.row.saturating_sub(1),
            Action::Down => self.row = (self.row + 1).min(last_row),
            Action::Left => self.col = self.col.saturating_sub(1),
            Action::Right => self.col = (self.col + 1).min(last_col),
            Action::FirstColumn => self.col = 0,
            Action::LastColumn => self.col = last_col,
            Action::PageUp => self.row = self.row.saturating_sub(page),
            Action::PageDown => self.row = (self.row + page).min(last_row),
            Action::Top => self.row = 0,
            Action::Bottom => self.row = last_row,
            Action::NextCell => {
                if self.col < last_col {
                    self.col += 1;
                } else if self.row < last_row {
                    self.col = 0;
                    self.row += 1;
                }
            }
            Action::PrevCell => {
                if self.col > 0 {
                    self.col -= 1;
                } else if self.row > 0 {
                    self.col = last_col;
                    self.row -= 1;
                }
            }
            // SR-2: 見出しの行の Enter は開閉。
            Action::Edit => match self.cur_head() {
                Some(g) => self.toggle_group(g),
                None => self.open_edit(),
            },
            Action::Save => {
                if self.drop_same_pending() {
                    self.open_review();
                } else {
                    self.message = Some(Msg::NothingToSave.text().into());
                }
            }
            Action::Clear => self.clear(),
            Action::Undo => {
                // BV-18: 消した直後のビューを戻す。
                if self.undo_view_delete() {
                    return;
                }
                // cell-edit.new-note-undo・cell-edit.delete-note-undo: 一番新しい手がノートの作成・削除ならそれを戻す。
                if self.undo_note_op() {
                    return;
                }
                // write-back.undo-save: 一番新しい手が保存なら、書いたファイルを保存の前に戻す。
                if self.undo_save(false) {
                    return;
                }
                let rows = self.changes.rows();
                if self.changes.undo() {
                    self.keep_in_place(rows);
                } else {
                    self.message = Some(Msg::NothingToUndo.text().into());
                }
            }
            Action::Redo => {
                if self.redo_note_op() {
                    return;
                }
                if self.undo_save(true) {
                    return;
                }
                let rows = self.changes.rows();
                if self.changes.redo() {
                    self.keep_in_place(rows);
                } else {
                    self.message = Some(Msg::NothingToRedo.text().into());
                }
            }
            Action::Quit => {
                self.drop_switch();
                self.begin_quit();
            }
            Action::CancelLoad => {
                if self.progress.done {
                    self.message = Some(Msg::LoadAlreadyDone.text().into());
                } else {
                    self.src.cancel();
                    self.progress = self.src.load(0);
                    self.progress.done = true;
                    self.cancelled = true;
                    self.refresh();
                    self.select_pending();
                    self.message = Some(Msg::LoadStopped.fill(&[&self.progress.loaded]));
                }
            }
            // ---- 表の形(grid.rs。BV-13・SR-3・NV-4) ----
            Action::PrevView => self.switch_view(false),
            Action::NextView => self.switch_view(true),
            Action::Narrower => self.resize_column(-1),
            Action::Wider => self.resize_column(1),
            Action::NarrowerNote => self.resize_note(-1),
            Action::WiderNote => self.resize_note(1),
            Action::AutoWidth => self.auto_width(),
            // ---- ヘルプとパレット(help.rs)・エディタとコピー(external.rs) ----
            Action::Help => self.open_help(),
            Action::Palette => self.open_palette(),
            Action::OpenEditor => self.request_editor(),
            Action::Copy => self.copy_cell(),
            Action::CopyRow => self.copy_row(),
            Action::CopyFile => self.copy_file(),
            Action::Detail => self.open_detail(),
            // ---- ビューの設定と帯(settings.rs。NV-13・NV-22) ----
            Action::ViewSettings => self.open_settings(),
            Action::FocusChips => self.focus_chips(),
            // ---- mdgrid のビューの書き出しと取り込み(native_views.rs。BV-19) ----
            Action::ExportBase => self.start_export(),
            Action::SortMenu => self.open_sorts(),
            Action::FilterMenu => self.open_filters(),
            Action::SetDefaultView => self.set_default_view(),
            Action::ExportTable => self.start_export_table(),
            Action::ImportBase => self.start_import(),
            // ---- 登録した表(places.rs。CLI-18・CLI-19) ----
            Action::OpenPlace => self.start_open_places(false),
            Action::RegisterPlace => self.start_register_place(),
            // ---- 名前を付けたセッション(sessions.rs。cli.session-screen-save) ----
            Action::SaveSession => self.start_save_session(),
            // ---- 最近開いた表(places.rs。cli.recent-list) ----
            Action::OpenRecent => self.start_open_recent(),
            // ---- リレーション(relations.rs。REL-4・REL-5) ----
            Action::OpenLink => self.start_open_link(),
            Action::LinkedRows => self.start_linked_rows(),
            // ---- 関係マップ(relmap.rs。REL-7) ----
            Action::RelationMap => self.open_relmap(),
            // ---- 木の画面(folder_tree.rs。TR-1・TR-5) ----
            Action::TreeView => self.open_tree(),
            // ---- ガントの画面(gantt.rs。GA-2) ----
            Action::GanttView => self.open_gantt(),
            // ---- カンバンの画面(kanban.rs。KB-2) ----
            Action::KanbanView => self.open_kanban(),
            // ---- グラフの画面(chart.rs。CH-2) ----
            Action::ChartView => self.open_chart(),
            Action::OpenUrl => self.open_url_here(),
            // ---- 親子(NV-27。grid.rs) ----
            Action::ToggleTree => self.toggle_tree(),
            Action::FoldAll => self.fold_all(),
            // ---- ワークスペース(workspace.rs。WS-2) ----
            Action::WsNew => self.start_ws_new(),
            Action::WsAdd => self.start_ws_add(),
            Action::WsRemove => self.start_ws_remove(),
            Action::WsOpen => self.start_ws_open(),
            Action::WsDrawer => self.open_drawer(),
            // ---- スターターから台帳を作る(starter.rs。ST-5) ----
            Action::StarterNew => self.start_starter_new(),
            // ---- キーの名前の変更と削除(native_io.rs。CE-29) ----
            Action::RenameKey => self.start_rename_key(),
            Action::RegexReplace => self.start_regex_replace(),
            Action::RuleRewrite => self.rule_rewrite(),
            // CE-35: 列の型を選び直す窓。
            Action::ColumnType => self.open_type_menu(),
            // ---- vim モードの写した値を入れる・直前の値をもう一度(vim.rs。screen.vim-paste・screen.vim-repeat) ----
            Action::Paste => self.vim_paste(),
            Action::Repeat => self.vim_repeat(),
            Action::RenameNote => self.start_rename_note(),
            Action::DeleteNote => self.start_delete_note(),
            Action::RestoreNote => self.start_restore_note(),
            Action::DeleteKey => self.start_delete_key(),
            // ---- 新しいノート(new_note.rs。CE-25) ----
            Action::NewNote => self.start_new_note(),
            Action::NewChildNote => self.start_linked_note(),
            // ---- その場の操作の一覧(menu.rs。SR-24) ----
            Action::Menu => self.open_menu(),
            // ---- 列の値の頻度表(freq.rs。NV-9) ----
            Action::Freq => self.open_freq(),
            // condition.digit-keys: 数字のキーの条件の入れ切り。
            Action::Cond1
            | Action::Cond2
            | Action::Cond3
            | Action::Cond4
            | Action::Cond5
            | Action::Cond6
            | Action::Cond7
            | Action::Cond8
            | Action::Cond9 => {
                if let Some(d) = action.cond_digit() {
                    self.toggle_digit(d);
                }
            }
            Action::ExprFilter => self.open_expr_filter(),
            Action::FocusNotice => self.focus_notice(),
            Action::AcrossSearch => self.start_across(),
            Action::RoutineRuns => self.start_routine_runs(),
            Action::AiProposals => self.start_ai_proposals(),
            Action::AiAsk => self.start_ai_ask(),
            _ => {}
        }
    }

    /// 取り消し・やり直しで値が変わった行を、元の位置に留める(NV-12)。`before` は前にためた変更のあった行。
    pub(crate) fn keep_in_place(&mut self, before: Vec<RowId>) {
        self.stay.extend(before);
        self.stay.extend(self.changes.rows());
        self.regrid = true;
    }

    pub(crate) fn set_mode(&mut self, mode: Mode) {
        // screen.vim-input-modes: 入力の欄を開いたら挿入のモードから。絞り込みの窓の値の入力は、打つたびに同じ
        // モードを当て直すので、モードが変わったときだけ。
        if mode != self.mode || mode != Mode::FilterText {
            self.vim.reset_input();
        }
        self.mode = mode;
        self.prefix = None;
        // stack.*: 並べた表で、画面いっぱいの窓との間を行き来したら大きさを合わせ直す(stack.rs)。
        if self.stack.is_some() {
            self.fit_stack_size();
        }
    }

    /// マウスのクリック(端末の桁と行。0 始まり)。キーと同じ意図に直して `apply` に渡す。
    /// 編集中に入力の外をクリックしたら確定を試み、確定できなければそのクリックを捨てる(CE-1)。
    /// 表では、選んでいない行のセルは選ぶだけ、選んだ行のセルは編集(見出しの行なら開閉)を始める(SR-6・SR-2)。
    /// 選んだ行のファイル名(行の名前の欄・`file.name` のセル)は `e` と同じくエディタで開く(SR-19)。
    /// 値の全体が URL のセルは、選んでいないセルなら選ぶだけ、選んでいるセルなら `O` と同じ道で開く
    /// (screen.url-click-open)。
    /// タブの帯はビューの切り替え(BV-13)、検索の欄は簡易の絞り込みの入力(NV-23)、
    /// 列の見出しの境界はドラッグの始まり(SR-3)。
    pub fn click(&mut self, x: u16, y: u16) {
        // stack.focus: 並べた表では、見出しの行はその表を選ぶだけ、ほかの表の行はその表を選んでからその行を選ぶ。
        // 選んでいる表の区画の中は、区画の中の位置で今までどおりに受ける(stack.rs)。
        let Some(y) = self.stack_point(x, y, true) else {
            return;
        };
        // notice.focus: 通知の欄の行のクリックは、欄へ移ってその項目を選ぶ(選んでいる項目なら移る)。
        if matches!(self.mode, Mode::Table | Mode::Notice) && usize::from(y) < self.notice_rows() {
            return self.notice_click(x, y);
        }
        if self.mode == Mode::Notice {
            self.set_mode(Mode::Table);
        }
        match self.mode {
            // CE-25: 新しいノートの入力では、カレンダーの日のクリックだけを受ける(外のクリックで作らない)。
            // CE-25: 新しいノートの窓は、カレンダーの日・候補・窓の欄の行・キーの行のクリックを受ける
            // (窓の外のクリックでは作らない。new_note.rs の note_click)。
            Mode::Edit | Mode::ListPick if self.note.flow.is_some() => {
                self.note_click(x, y);
                return;
            }
            // screen.checklist-keys・screen.window-key-hints: リストの選択の窓の候補・「[ 決める ]」の行・下の縁のキー。
            Mode::ListPick => return self.pick_click(x, y),
            Mode::Edit => {
                // 詳細の表示からの編集は、詳細の入力の位置で判定する(NV-6)。
                let inside = if self.detail.is_some() {
                    super::detail::in_detail_input(self, x, y)
                } else {
                    view::in_input(self, x, y)
                };
                if inside {
                    return;
                }
                // CE-3: 候補のリストの項目のクリックはその候補を選んで確定。
                if self.list_click(x, y) {
                    return;
                }
                // CE-20: カレンダーの日のクリックはその日を選ぶ(窓の中のほかの所は何もしない)。
                if self.calendar_click(x, y) {
                    return;
                }
                self.apply(Action::Commit);
                if self.mode != Mode::Table {
                    return;
                }
            }
            Mode::Table => {
                // SR-42・REL-8: ヘッダーの右の端の画面の型のメニューと設定のボタン。
                if let Some(b) = super::bands::header_button_at(self, x, y) {
                    self.message = None;
                    return self.press_header_button(b);
                }
            }
            // NV-23: 検索の欄で打っているとき、欄のクリックはそのまま、欄の外のクリックは欄を抜けて
            // (絞り込みは残す)表のクリックとして扱う。
            Mode::Filter if self.shows(mdgrid::display::Item::SearchBar) => {
                if view::bar_at(self, x, y) {
                    return;
                }
                self.apply(Action::Commit);
            }
            // NV-18: 設定の画面の項目とボタンのクリック。
            Mode::Settings => return self.settings_click(x, y),
            // navigation.detail-click-select・navigation.detail-url-open: 項目の行のクリックで選び、選んでいる
            // URL の値のクリックで開く。
            Mode::Detail => return self.detail_click(x, y),
            // screen.help-run: ヘルプの項目のクリックで選び、選んでいる項目のクリックで Enter と同じ。
            Mode::Help => return self.help_click(x, y),
            // SR-24: 一覧の項目のクリックで実行して閉じ、窓の外のクリックで閉じるだけ。
            Mode::Menu => return self.menu_click(x, y),
            // NV-9: 頻度表の項目のクリックで絞って閉じ、窓の外のクリックで閉じるだけ。
            Mode::Freq => return self.freq_click(x, y),
            Mode::Sorts => return self.sorts_click(x, y),
            // WS-8: 引き出しの行のクリックで移り、外(ヘッダーのボタンを含む)のクリックで閉じる。
            Mode::Drawer => return self.drawer_click(x, y),
            // REL-8: 画面の型のメニューの行のクリックで切り替え、外のクリックで閉じる。
            Mode::ScreenMenu => return self.screen_menu_click(x, y),
            // workspace.switch-open: 切り替えの一覧の行のクリックで移り、外のクリックで閉じる。
            Mode::Switch => return self.switcher_click(x, y),
            // keyboard.changes-notice: 知らせの窓の下の縁のキーと、窓の外のクリックで閉じる。
            Mode::KeyChanges => return self.key_changes_click(x, y),
            Mode::ColumnType => return self.type_menu_click(x, y),
            // NV-29: 絞り込みの窓の行のクリック、外のクリックで閉じる。
            Mode::FilterWin | Mode::FilterText => return self.filters_click(x, y),
            Mode::Relations => {
                // SR-42: ヘッダーのパンくず(表の名前は表の画面に戻ってから引き出しを開き、範囲の名前は関係マップの
                // 上に切り替えの一覧を開く。screen.breadcrumb-switch)。
                match super::bands::crumb_part_at(self, x, y) {
                    Some(super::bands::CrumbPart::Table) => {
                        self.relmap = None;
                        self.set_mode(Mode::Table);
                        self.open_drawer();
                        return;
                    }
                    Some(super::bands::CrumbPart::Scope) => return self.open_switcher(),
                    None => {}
                }
                // CE-25: 関係マップでも「+ 新規」(選んでいる表に作る)。
                if super::new_note::button_at(self, x, y) {
                    self.apply(Action::NewNote);
                    return;
                }
                // SR-42・REL-8: 画面の型のメニューと設定のボタン(設定は表の画面に戻ってから開く)。
                if let Some(b) = super::bands::header_button_at(self, x, y) {
                    self.message = None;
                    return self.press_header_button(b);
                }
                // REL-12: 一覧・盤・つながった行のクリック。
                self.relmap_click(x, y);
                return;
            }
            Mode::Gantt => {
                // SR-42: ヘッダーのパンくず(表の名前は表の画面に戻ってから引き出しを開き、範囲の名前はこの画面の
                // 上に切り替えの一覧を開く。screen.breadcrumb-switch)。
                match super::bands::crumb_part_at(self, x, y) {
                    Some(super::bands::CrumbPart::Table) => {
                        self.close_gantt();
                        self.open_drawer();
                        return;
                    }
                    Some(super::bands::CrumbPart::Scope) => return self.open_switcher(),
                    None => {}
                }
                // SR-42・REL-8: 画面の型のメニューと設定のボタン(設定は表の画面に戻ってから開く)。
                if let Some(b) = super::bands::header_button_at(self, x, y) {
                    self.message = None;
                    return self.press_header_button(b);
                }
                // GA-4: 行のクリック。
                self.gantt_click(x, y);
                return;
            }
            Mode::Kanban => {
                // SR-42: ヘッダーのパンくず(表の名前は表の画面に戻ってから引き出しを開き、範囲の名前はこの画面の
                // 上に切り替えの一覧を開く。screen.breadcrumb-switch)。
                match super::bands::crumb_part_at(self, x, y) {
                    Some(super::bands::CrumbPart::Table) => {
                        self.close_kanban();
                        self.open_drawer();
                        return;
                    }
                    Some(super::bands::CrumbPart::Scope) => return self.open_switcher(),
                    None => {}
                }
                // SR-42・REL-8: 画面の型のメニューと設定のボタン(設定は表の画面に戻ってから開く)。
                if let Some(b) = super::bands::header_button_at(self, x, y) {
                    self.message = None;
                    return self.press_header_button(b);
                }
                // KB-3: 札と見出しのクリック。
                self.kanban_click(x, y);
                return;
            }
            Mode::Chart => {
                // SR-42: ヘッダーのパンくず(表の名前は表の画面に戻ってから引き出しを開き、範囲の名前はこの画面の
                // 上に切り替えの一覧を開く。screen.breadcrumb-switch)。
                match super::bands::crumb_part_at(self, x, y) {
                    Some(super::bands::CrumbPart::Table) => {
                        self.close_chart();
                        self.open_drawer();
                        return;
                    }
                    Some(super::bands::CrumbPart::Scope) => return self.open_switcher(),
                    None => {}
                }
                // SR-42・REL-8: 画面の型のメニューと設定のボタン(設定は表の画面に戻ってから開く)。
                if let Some(b) = super::bands::header_button_at(self, x, y) {
                    self.message = None;
                    return self.press_header_button(b);
                }
                // CH-8: 項目のクリック。
                self.chart_click(x, y);
                return;
            }
            Mode::Tree => {
                // SR-42: ヘッダーのパンくず(表の名前は表の画面に戻ってから引き出しを開き、範囲の名前はこの画面の
                // 上に切り替えの一覧を開く。screen.breadcrumb-switch)。
                match super::bands::crumb_part_at(self, x, y) {
                    Some(super::bands::CrumbPart::Table) => {
                        self.close_tree();
                        self.open_drawer();
                        return;
                    }
                    Some(super::bands::CrumbPart::Scope) => return self.open_switcher(),
                    None => {}
                }
                // SR-42・REL-8: 画面の型のメニューと設定のボタン(設定は表の画面に戻ってから開く)。
                if let Some(b) = super::bands::header_button_at(self, x, y) {
                    self.message = None;
                    return self.press_header_button(b);
                }
                // TR-7: フォルダ・開閉の印・右の行・タブの行のクリック。
                self.tree_click(x, y);
                return;
            }
            Mode::Chips => {
                if let Some(i) = view::chip_at(self, x, y) {
                    self.message = None;
                    self.remove_chip(i);
                    self.refresh_if_needed();
                }
                return;
            }
            _ => return,
        }
        // SR-42: ヘッダーのパンくずの表の名前で表の一覧の引き出し(WS-8)、範囲の名前で切り替えの一覧
        // (screen.breadcrumb-switch)。
        if let Some(part) = super::bands::crumb_part_at(self, x, y) {
            self.message = None;
            match part {
                super::bands::CrumbPart::Table => self.open_drawer(),
                super::bands::CrumbPart::Scope => self.open_switcher(),
            }
            return;
        }
        // NV-30: 下の帯の問題の数で、問題のある行だけに絞る・外す。
        if super::bands::problems_at(self, x, y) {
            self.apply(Action::ProblemsOnly);
            return;
        }
        // routine.screen-create: 下の帯のルーチンの回の知らせで、作るノートの名前を並べて確かめる(tbd~routine.offer-key)。
        if super::bands::routine_at(self, x, y) {
            self.apply(Action::RoutineRuns);
            return;
        }
        // ai.proposal-notice: 下の帯の AI の案の数で、案を並べる。
        if super::bands::proposals_at(self, x, y) {
            self.apply(Action::AiProposals);
            return;
        }
        // CE-25: ビューの帯の「+ 新規」で新しいノートの名前の欄を開く。
        if super::new_note::button_at(self, x, y) {
            self.apply(Action::NewNote);
            return;
        }
        // NV-23: ビューの帯のボタン(絞り込み・並べ替えは窓、分類・列はビューの設定の画面)。
        if let Some(b) = super::bands::view_button_at(self, x, y) {
            self.message = None;
            self.press_view_button(b);
            return;
        }
        // NV-23: 検索の欄のクリックで欄に入る(`\` と同じ)。
        if view::bar_at(self, x, y) {
            self.apply(Action::QuickFilter);
            return;
        }
        // NV-22: 帯の項目のクリックでその条件を外す。
        if let Some(i) = view::chip_at(self, x, y) {
            self.message = None;
            self.remove_chip(i);
            self.refresh_if_needed();
            return;
        }
        if let Some(i) = view::tab_at(self, x, y) {
            self.message = None;
            self.select_view(i);
            return;
        }
        if let Some(d) = view::boundary_at(self, x, y) {
            self.drag = Some(d);
            return;
        }
        // CE-35: 列の見出しの型の印のクリックで、その列の型の窓。
        if let Some(j) = view::type_mark_at(self, x, y) {
            self.message = None;
            self.col = j;
            self.open_type_menu();
            return;
        }
        // NV-3: 列の見出しのクリックで一時的な並べ替え。
        if let Some(j) = view::header_at(self, x, y) {
            self.message = None;
            self.col = j;
            self.cycle_sort();
            self.refresh_if_needed();
            return;
        }
        // navigation.parent-child-away-fold: 添えた薄い行の ▾/▸ の印は、その下の子孫を畳む・開く(行は選べないまま)。
        if let Some(p) = view::ghost_mark_at(self, x, y) {
            self.message = None;
            self.toggle_away(&p);
            return;
        }
        if let Some((i, j)) = view::hit(self, x, y) {
            // NV-27: 名前の欄の ▾/▸ の印は、その行の子孫を畳む・開く。
            let row = match self.slots.get(i) {
                Some(super::grid::Slot::Row(r)) => self.rows.get(*r).cloned(),
                _ => None,
            };
            // 高さが2行より多い行では、印のある1行目だけ。
            let first_line =
                super::rows::slot_y(self, i).map(|dy| view::data_y(self) + dy) == Some(y as usize);
            if first_line
                && row
                    .as_ref()
                    .is_some_and(|r| view::tree_mark_at(self, r, x as usize))
            {
                self.row = i;
                self.message = None;
                self.toggle_tree();
                return;
            }
            let same_row = i == self.row;
            let same_cell = same_row && j == self.col;
            let in_name = {
                let lay = view::layout(self);
                let x0 = lay.label_x();
                (x0..x0 + lay.label_w).contains(&(x as usize))
            };
            // screen.url-click-open: 値の全体が http・https の URL のセル(行の名前の欄は除く)。
            let url = match (&row, self.cols.get(j)) {
                (Some(r), Some(c)) if !in_name => self.value_url(r, c),
                _ => None,
            };
            self.row = i;
            self.col = j;
            self.message = None;
            if !same_row {
                self.moved();
                self.refresh_if_needed();
            }
            self.scroll_into_view();
            // screen.url-click-open・tbd~screen.url-click-edit: URL のセルは、選んでいないセルなら選ぶだけ、
            // 選んでいるセルなら `O` と同じ道で開く(クリックでは直さない)。
            if let Some(url) = url {
                if same_cell {
                    self.open_url(&url);
                }
                return;
            }
            if same_row {
                // SR-19: 選んだ行のファイル名(行の名前の欄・`file.name` のセル)は `e` と同じ。
                let file_name = self.cols.get(j).is_some_and(|c| c == "file.name");
                // 名前の欄は、名前の字の上だけ(字下げ・親子の線・開閉の印の上は、選ぶだけ)。
                let on_name = in_name
                    && row
                        .as_ref()
                        .is_none_or(|r| view::name_text_at(self, r, x as usize));
                if in_name && !on_name {
                    return;
                }
                if (on_name || file_name) && self.cur_row().is_some() {
                    self.apply(Action::OpenEditor);
                } else {
                    self.apply(Action::Edit);
                }
            }
        }
    }

    /// 組み立て直しを頼まれていれば組み立て直す。
    pub(crate) fn refresh_if_needed(&mut self) {
        if std::mem::take(&mut self.regrid) {
            self.refresh();
        }
        // navigation.filter-stack: マウスで絞り込みが変わったときも1段に数える。
        self.track_narrow();
        self.scroll_into_view();
    }

    /// ホイール(SR-6)。表では上下、保存の確認ではファイルの選択。
    pub fn wheel(&mut self, down: bool) {
        let a = match (self.mode, down) {
            (Mode::Table, true) => Action::Down,
            (Mode::Table, false) => Action::Up,
            (Mode::Confirm, true) => Action::NextFile,
            (Mode::Confirm, false) => Action::PrevFile,
            // screen.help-run: ヘルプは選びでなく本文を流す(選んだ項目が見えなくなれば見えている項目へ)。
            (Mode::Help, _) => return self.help_wheel(down),
            (Mode::Detail, true) => Action::Down,
            (Mode::Detail, false) => Action::Up,
            (Mode::Settings, true) => Action::Down,
            (Mode::Settings, false) => Action::Up,
            (Mode::Menu, true) => Action::Down,
            (Mode::Menu, false) => Action::Up,
            (Mode::Freq, true) => Action::Down,
            (Mode::Freq, false) => Action::Up,
            (Mode::Sorts, true) => Action::Down,
            (Mode::Sorts, false) => Action::Up,
            (Mode::Drawer, true) => Action::Down,
            (Mode::Drawer, false) => Action::Up,
            (Mode::ScreenMenu, true) => Action::Down,
            (Mode::ScreenMenu, false) => Action::Up,
            (Mode::Switch, true) => Action::Down,
            (Mode::Switch, false) => Action::Up,
            (Mode::ColumnType, true) => Action::Down,
            (Mode::ColumnType, false) => Action::Up,
            (Mode::FilterWin, true) => Action::Down,
            (Mode::FilterWin, false) => Action::Up,
            // REL-12: 関係マップでは表を上下に選ぶ。
            (Mode::Relations, true) => Action::Down,
            (Mode::Relations, false) => Action::Up,
            // TR-7: 木の画面では、選んでいる欄で上下に選ぶ(行の操作の窓が開いていれば窓の中)。
            (Mode::Tree, true) => Action::Down,
            (Mode::Tree, false) => Action::Up,
            // GA-4: ガントの画面では行を上下に選ぶ。
            (Mode::Gantt, true) => Action::Down,
            (Mode::Gantt, false) => Action::Up,
            // KB-3: カンバンの画面では選んでいるレーンの札を上下に選ぶ。
            (Mode::Kanban, true) => Action::Down,
            (Mode::Kanban, false) => Action::Up,
            // CH-8: グラフの画面では選びを1つ動かす。
            (Mode::Chart, true) => Action::Down,
            (Mode::Chart, false) => Action::Up,
            _ => return,
        };
        self.apply(a);
    }

    /// 横のホイール(SR-6)。表では `h`・`l` と同じに左右の列へ。ほかの画面では何もしない。
    pub fn hwheel(&mut self, right: bool) {
        if self.mode == Mode::Table {
            self.apply(if right { Action::Right } else { Action::Left });
        } else if self.mode == Mode::Gantt {
            // GA-4: ガントでは時間軸を動かす。
            self.gantt_hwheel(right);
        } else if self.mode == Mode::Kanban {
            // KB-3: カンバンではレーンを移る。
            self.kanban_hwheel(right);
        } else if self.mode == Mode::Chart {
            // CH-8: グラフでは選びを左右に動かす。
            self.apply(if right { Action::Right } else { Action::Left });
        }
    }

    /// shift を押したホイール(SR-6)。表・ガント・カンバンでは横のホイールと同じにし(screen.mouse-shift-wheel-wide。
    /// 横のホイールの無いマウスで横へ流すため)、ほかの画面では縦のホイールのまま(グラフの棒は横に動かないため)。
    pub fn shift_wheel(&mut self, down: bool) {
        if matches!(self.mode, Mode::Table | Mode::Gantt | Mode::Kanban) {
            self.hwheel(down);
        } else {
            self.wheel(down);
        }
    }
}

impl App {
    /// 今のテーマの色の表に、`[colors]` の上書きを当てたもの(SR-40)。テーマが default なら None。
    pub(crate) fn palette(&self) -> Option<mdgrid::theme::Palette> {
        self.theme.palette().map(|p| self.colors.apply(p))
    }
}

impl App {
    /// NV-23: ビューの帯のボタンを押した。
    pub(crate) fn press_view_button(&mut self, b: super::bands::ViewButton) {
        use super::bands::ViewButton as B;
        use super::settings::Sec;
        match b {
            B::Filter => self.open_filters(),
            B::Sort => self.open_sorts(),
            B::Group => self.open_settings_at(Sec::Group),
            B::Columns => self.open_settings_at(Sec::Columns),
        }
    }

    /// SR-42・REL-8: ヘッダーの右の端のボタンを押した。関係マップでは、設定は表の画面に戻ってから開く。
    pub(crate) fn press_header_button(&mut self, b: super::bands::HeaderButton) {
        use super::bands::HeaderButton as H;
        match b {
            H::Menu => self.open_screen_menu(),
            // CE-25: ビューの帯を出さないときの「+ 新規」。
            H::New => self.apply(Action::NewNote),
            // workspace.switch-button: キーと同じく、どの画面からでも一覧を開く。
            H::Switch => self.apply(Action::WsSwitch),
            H::Settings => {
                // 表でない画面の型からは、表の画面に戻ってから開く。
                if Screen::of_mode(self.mode).is_some_and(|s| s != Screen::Table) {
                    self.close_screen();
                }
                self.apply(Action::ViewSettings);
            }
        }
    }
}
