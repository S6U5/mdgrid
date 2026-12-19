//! キーの表(SR-4)。`(モード, キー) → 動作` と、表示名・ヘルプの節・下の帯での順位を1つの表に持つ。
//! 振り分け(`lookup`)と下の帯(`hints`)は、どちらもこの表から作る。
//! 全角の英数字と `、`・`・` は半角のキーに直してから引く(SR-17)。
//! 画面は `App` が持つ表の写し(既定は `BINDINGS`)を引く。設定での割り当て直し(SR-13)は `rebind` で写しを上書きする。

use mdgrid::i18n::{self, Lang, Msg};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// キーの効くモード(SR-16)。表・編集(1行の入力ボックス)・保存の確認(差分)・終了の確認。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Table,
    Edit,
    Confirm,
    Quit,
    /// ヘルプ(SR-5)。
    Help,
    /// コマンドのパレット(SR-14)。
    Palette,
    /// 検索の語の入力(NV-1)。
    Search,
    /// 簡易の絞り込みの語の入力(NV-2)。
    Filter,
    /// 詳細の表示(NV-6・SR-16)。
    Detail,
    /// ビューの設定の画面(NV-13・NV-18)。
    Settings,
    /// ビューの設定の値の入力(含む・含まない・比較の値。NV-19)。
    SettingsText,
    /// 表の上の帯の項目を選ぶ(NV-16・NV-22)。
    Chips,
    /// リストの選択(CE-16・CE-17・CE-19)。
    ListPick,
    /// その場の操作の一覧(SR-24。menu.rs)。
    Menu,
    /// 列の値の頻度表(NV-9。freq.rs)。
    Freq,
    /// 並べ替えの窓(NV-24。sorts.rs)。
    Sorts,
    /// 関係マップ(REL-7。relmap.rs)。
    Relations,
    /// 表の一覧の引き出し(WS-8。drawer.rs)。
    Drawer,
    /// 絞り込みの窓(NV-29。filters.rs)。
    FilterWin,
    /// 絞り込みの窓の値の入力(含む・含まない・比べる。NV-29)。
    FilterText,
    /// 画面の型のメニューの窓(REL-8。screen_menu.rs)。
    ScreenMenu,
    /// 列の型の窓(CE-35。type_menu.rs)。
    ColumnType,
    /// 木の画面(TR-1。folder_tree.rs)。
    Tree,
    /// ガントの画面(GA-2。gantt.rs)。
    Gantt,
    /// カンバンの画面(KB-2。kanban.rs)。
    Kanban,
    /// グラフの画面(CH-2。chart.rs)。
    Chart,
    /// 通知の欄(notice.focus。notices.rs)。
    Notice,
    /// vim モードの入力の欄のノーマルのモード(screen.vim-normal-keys。vim.rs)。`App::mode` にはならず、
    /// 入力の欄がノーマルのモードの間、キーを先にこのモードの表で引く。
    InputNormal,
    /// お気に入りのワークスペースの切り替えの一覧(workspace.switch-*。switch.rs)。
    Switch,
    /// 既定のキーの変更の知らせと一覧(keyboard.changes-notice。key_notice.rs)。
    KeyChanges,
}

impl Mode {
    /// 表示名の文言(SR-23)。
    pub fn msg(self) -> Msg {
        match self {
            Mode::Table => Msg::ModeTable,
            Mode::Edit => Msg::ModeEdit,
            Mode::Confirm => Msg::ModeConfirm,
            Mode::Quit => Msg::ModeQuit,
            Mode::Help => Msg::ModeHelp,
            Mode::Palette => Msg::ModePalette,
            Mode::Search => Msg::ModeSearch,
            Mode::Filter => Msg::ModeFilter,
            Mode::Detail => Msg::ModeDetail,
            Mode::Settings => Msg::ModeSettings,
            Mode::SettingsText => Msg::ModeSettingsText,
            Mode::Chips => Msg::ModeChips,
            Mode::ListPick => Msg::ModeListPick,
            Mode::Menu => Msg::ModeMenu,
            Mode::Freq => Msg::ModeFreq,
            Mode::Sorts => Msg::ModeSorts,
            Mode::Relations => Msg::ModeRelations,
            Mode::Drawer => Msg::ModeDrawer,
            Mode::FilterWin => Msg::ModeFilterWin,
            Mode::FilterText => Msg::ModeFilterText,
            Mode::ScreenMenu => Msg::ModeScreenMenu,
            Mode::ColumnType => Msg::ModeColumnType,
            Mode::Tree => Msg::ModeTree,
            Mode::Gantt => Msg::ModeGantt,
            Mode::Kanban => Msg::ModeKanban,
            Mode::Chart => Msg::ModeChart,
            Mode::Notice => Msg::ModeNotice,
            Mode::InputNormal => Msg::ModeInputNormal,
            Mode::Switch => Msg::ModeSwitch,
            Mode::KeyChanges => Msg::ModeKeyChanges,
        }
    }

    /// 今の言語の表示名(下の帯・ヘルプ・警告)。
    pub fn label(self) -> &'static str {
        self.msg().text()
    }

    /// 設定の `[keys.<モード>]` に書く名前(SR-13・SR-16。英語の小文字)。
    pub fn name(self) -> &'static str {
        match self {
            Mode::Table => "table",
            Mode::Edit => "edit",
            Mode::Confirm => "review",
            Mode::Quit => "quit",
            Mode::Help => "help",
            Mode::Palette => "palette",
            Mode::Search => "search",
            Mode::Filter => "filter",
            Mode::Detail => "detail",
            Mode::Settings => "settings",
            Mode::SettingsText => "settings_input",
            Mode::Chips => "chips",
            Mode::ListPick => "list_select",
            Mode::Menu => "menu",
            Mode::Freq => "freq",
            Mode::Sorts => "sorts",
            Mode::Relations => "relations",
            Mode::Drawer => "drawer",
            Mode::FilterWin => "filter_window",
            Mode::FilterText => "filter_input",
            Mode::ScreenMenu => "screen_menu",
            Mode::ColumnType => "column_type",
            Mode::Tree => "tree",
            Mode::Gantt => "gantt",
            Mode::Kanban => "kanban",
            Mode::Chart => "chart",
            Mode::Notice => "notice",
            Mode::InputNormal => "input_normal",
            Mode::Switch => "switch",
            Mode::KeyChanges => "key_changes",
        }
    }

    pub const ALL: [Mode; 30] = [
        Mode::Table,
        Mode::Edit,
        Mode::Palette,
        Mode::Confirm,
        Mode::Detail,
        Mode::Quit,
        Mode::Help,
        Mode::Search,
        Mode::Filter,
        Mode::Settings,
        Mode::SettingsText,
        Mode::Chips,
        Mode::ListPick,
        Mode::Menu,
        Mode::Freq,
        Mode::Sorts,
        Mode::Relations,
        Mode::Drawer,
        Mode::FilterWin,
        Mode::FilterText,
        Mode::ScreenMenu,
        Mode::ColumnType,
        Mode::Tree,
        Mode::Gantt,
        Mode::Kanban,
        Mode::Chart,
        Mode::Notice,
        Mode::InputNormal,
        Mode::Switch,
        Mode::KeyChanges,
    ];

    /// 設定のモードの名前を引く。英語の名前(`table`)と、どちらの言語の表示名(`表`・`Table`)も受ける
    /// (設定の書き方が画面の言語で変わらないように)。
    pub fn by_name(name: &str) -> Option<Mode> {
        // NV-1・NV-2(2026-10-11): `/` を「探す」、上の欄を「検索」と呼び直す前の表示名は、書いた設定の意味が
        // 変わらないように前のモードに読む(新しい表示名より先)。
        let is = |m: Msg| name == m.ja() || name == m.en();
        let old = if is(Msg::OldModeSearch) {
            Some(Mode::Search)
        } else if is(Msg::OldModeFilter) {
            Some(Mode::Filter)
        } else {
            None
        };
        // 今の表示名は台帳のどの言語でも受ける(前の表示名は英日の設定の名残なので英日だけ)。
        old.or_else(|| {
            Mode::ALL
                .into_iter()
                .find(|m| m.name() == name || Lang::ALL.iter().any(|l| m.msg().get(*l) == name))
        })
    }

    /// 文字を入力に使うモード(前置きのキーを持たない)。
    pub(crate) fn takes_text(self) -> bool {
        matches!(
            self,
            Mode::Edit
                | Mode::Palette
                | Mode::Search
                | Mode::Filter
                | Mode::SettingsText
                | Mode::ListPick
                | Mode::FilterText
        )
    }
}

/// 振り分け先(意図)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    FirstColumn,
    LastColumn,
    PageUp,
    PageDown,
    Top,
    Bottom,
    NextCell,
    PrevCell,
    Edit,
    Clear,
    Undo,
    Redo,
    Save,
    Quit,
    CancelLoad,
    // 編集(CE-1・CE-11)
    Commit,
    Cancel,
    Revert,
    ClearInput,
    CommitNext,
    CommitPrev,
    CursorLeft,
    CursorRight,
    CursorHome,
    CursorEnd,
    DeleteBack,
    DeleteForward,
    /// 候補のリストで上・下の候補へ(CE-3)。
    ListUp,
    ListDown,
    /// 日付の入力で今日にする(CE-21)。
    Today,
    /// カレンダーで前の月・次の月・前の年・次の年(CE-23・CE-24)。
    /// カレンダーが出ていなければ ←→(文字のカーソル)・↑↓(候補)と同じ。
    PrevMonth,
    NextMonth,
    PrevYear,
    NextYear,
    /// 日時のカレンダーで、日と時刻の欄のどちらを選ぶかを切り替える(CE-30・CE-31)。
    TimeFocus,
    // 保存の確認(WB-9・WB-16)
    SaveAll,
    Back,
    NextFile,
    PrevFile,
    /// screen.settings-apply-key: ビューの設定の画面の「反映」をキーで。
    ApplySettings,
    /// navigation.detail-next-note: 詳細の表示のまま、次・前のノートへ移る。
    NextNote,
    PrevNote,
    Overwrite,
    DiscardRow,
    // 終了の確認(WB-11)
    QuitSave,
    QuitDiscard,
    // ヘルプとパレット(SR-5・SR-14)
    Help,
    Palette,
    /// ヘルプ・パレットを閉じる。
    Close,
    /// パレットの選んだ候補を実行する。
    Run,
    // 外へ(SR-8・OUT-1)
    OpenEditor,
    Copy,
    CopyRow,
    /// output.copy-file: 選んだ行のノートのファイルの中身をコピーする(既定のキーなし。パレットから)。
    CopyFile,
    // 表の形(BV-13・SR-3・NV-4)
    PrevView,
    NextView,
    Narrower,
    Wider,
    /// screen.note-column-key-width: ノートの欄(ファイル名の所)の幅を1桁変える。
    NarrowerNote,
    WiderNote,
    /// screen.auto-width: 手で決めた幅を捨てて、幅を自動に戻す。
    AutoWidth,
    // 移動・検索・絞り込み・選択(NV-1・NV-2・NV-5・NV-7・NV-8・SR-18)
    HalfPageDown,
    HalfPageUp,
    Search,
    SearchNext,
    SearchPrev,
    QuickFilter,
    Mark,
    Visual,
    ExtendUp,
    ExtendDown,
    SelectAll,
    /// Esc: 選択を解く。選択が無ければ簡易の絞り込みを解く(SR-18)。
    Escape,
    HighlightSame,
    FilterSame,
    /// NV-30: 次・前の問題(CV-9)のセルへ跳ぶ。
    NextProblem,
    PrevProblem,
    /// NV-30: 問題のある行だけに絞る・外す。
    ProblemsOnly,
    // 並べ替えと列(NV-3・NV-4)
    Sort,
    HideColumn,
    ShowColumn,
    /// CE-28: どのノートにも無いキーの列を足す。
    AddColumn,
    /// CE-29: 列のキーの名前を、全部のノートで変える。
    RenameKey,
    /// cell-edit.regex-replace: 今の列の選んだ行の値を正規表現で置き換える。
    RegexReplace,
    /// routine.rule-rewrite: 型が `recurrence` の列の選んだ行の決まりを、画面の言語の形に書き直す。
    RuleRewrite,
    /// navigation.filter-stack: 絞り込みを1段前に戻す。
    FilterBack,
    /// CE-34: 選んだ行のノートの名前を変える。
    RenameNote,
    /// cell-edit.delete-note-menu: 選んだ行のノートをごみ箱へ動かす。
    DeleteNote,
    /// cell-edit.trash-restore-list: ごみ箱のノートを選んで元の場所へ戻す。
    RestoreNote,
    /// CE-29: 列のキーを、全部のノートから消す。
    DeleteKey,
    /// CE-35: 列の型を選び直す窓を開く。
    ColumnType,
    MoveColumnLeft,
    MoveColumnRight,
    Freeze,
    // 詳細の表示(NV-6)
    Detail,
    // ビューの設定と帯(NV-13〜NV-22)
    ViewSettings,
    FocusChips,
    NextSection,
    PrevSection,
    /// navigation.settings-sections-digits: ビューの設定の画面で、左の一覧の番号(1〜9)の区画へ移る。
    /// 名前は番号ごと(`go_to_section_3`)。ヘルプでは1行にまとめる(help.rs)。
    GoToSection(u8),
    Toggle,
    MoveItemUp,
    MoveItemDown,
    RemoveItem,
    // mdgrid のビュー(BV-19)。キーは割り当てず、パレットのコマンド(`COMMANDS`)から。
    ExportBase,
    ImportBase,
    /// OUT-2: 画面の表をファイルに書き出す。
    ExportTable,
    /// CLI-19: 登録した表の一覧を出して開く。
    OpenPlace,
    /// CLI-18: 今の表を登録する。
    RegisterPlace,
    /// REL-4: 今のセルのリンクの行き先を開く。
    OpenLink,
    /// REL-5: 今の行を指しているノート(つながった行)。
    LinkedRows,
    /// REL-7・REL-8: 関係マップと表の画面を切り替える。
    RelationMap,
    /// NV-27: 親子で並べた表で、選んだ行の子孫を畳む・開く。
    ToggleTree,
    /// navigation.fold-all: まとまりと子のある行を、全部畳む・全部開く。
    FoldAll,
    /// WS-2: この表でワークスペースを作る・足す・外す・ワークスペースを開く。
    WsNew,
    WsAdd,
    WsRemove,
    WsOpen,
    /// WS-8: 表の一覧の引き出しを開け閉めする。
    WsDrawer,
    /// ST-5: スターターから台帳を作る(パレットから)。
    StarterNew,
    // 新しいノート(CE-25・CE-27)。ヘッダーの「+ 新規」とパレットからも。
    NewNote,
    /// cell-edit.new-child-note: 選んだ行の子のノート(親のキーの列に選んだ行へのリンクを入れる)。
    NewChildNote,
    /// CE-26: 新しいノートの窓で、どの欄からでも作る(既定 Ctrl+S)。
    CreateNote,
    /// CE-33: 新しいノートの窓で、作ってすぐエディタで開く(既定 Ctrl+E)。
    CreateNoteEdit,
    /// その場の操作の一覧を開く(SR-24)。セルの右クリックからも。
    Menu,
    /// 選んでいる列の値の頻度表を開く(NV-9)。
    Freq,
    /// 並べ替えの窓を開く(NV-24)。
    SortMenu,
    /// 絞り込みの窓を開く(NV-29)。
    FilterMenu,
    /// 今のビューを既定のビューにする(NV-25)。
    SetDefaultView,
    /// TR-1: 表と木の画面を切り替える。
    TreeView,
    /// TR-5: 行の http・https の URL を OS の既定のブラウザで開く。
    OpenUrl,
    /// GA-2: 表とガントの画面を切り替える。
    GanttView,
    /// GA-4: ガントの時間軸の単位を細かく(月 → 週 → 日)。
    ZoomIn,
    /// GA-4: ガントの時間軸の単位を粗く(日 → 週 → 月)。
    ZoomOut,
    /// gantt.range-key: ガントの期間を切り替える(今週 → 今月 → 四半期 → 全体)。
    GanttRange,
    /// gantt.edit-move: ガントの選んだ行の棒を1単位前へ動かす(日付を書き換える)。
    BarEarlier,
    /// gantt.edit-move: ガントの選んだ行の棒を1単位後ろへ動かす(日付を書き換える)。
    BarLater,
    /// gantt.edit-resize: ガントの選んだ行の棒の終わりを1単位伸ばす。
    BarLonger,
    /// gantt.edit-resize: ガントの選んだ行の棒の終わりを1単位縮める。
    BarShorter,
    /// KB-2: 表とカンバンの画面を切り替える。
    KanbanView,
    /// KB-4: カンバンの札を左のレーンへ動かす(状態の値を書き換える)。
    MoveCardLeft,
    /// KB-4: カンバンの札を右のレーンへ動かす(状態の値を書き換える)。
    MoveCardRight,
    /// kanban.move-stay: カンバンの札を左のレーンへ動かし、選ぶ所は元のレーンに残す。
    MoveCardLeftStay,
    /// kanban.move-stay: カンバンの札を右のレーンへ動かし、選ぶ所は元のレーンに残す。
    MoveCardRightStay,
    /// tree.move-row-pick: 木の画面の右の行を別のフォルダへ移す(左の欄で移す先を選ぶ)。
    TreeMoveRow,
    /// CH-2: 表とグラフの画面を切り替える。
    ChartView,
    /// CH-8: グラフの種類を次へ(棒 → 積み上げ棒 → 折れ線 → 散布図 → ヒートマップ)。
    ChartKindNext,
    /// CH-8: グラフの種類を前へ。
    ChartKindPrev,
    /// CH-8: グラフの分ける列を次へ。
    ChartX,
    /// CH-8: グラフの値を次へ(件数 → 数の列)。
    ChartY,
    /// CH-8: グラフの集め方を次へ(合計 → 平均 → 最小 → 最大)。
    ChartAgg,
    /// CH-8: グラフの内訳の列を次へ。
    ChartBy,
    /// CH-8: グラフの日付の単位を細かく(月 → 週 → 日)。
    ChartFiner,
    /// CH-8: グラフの日付の単位を粗く(日 → 週 → 月)。
    ChartCoarser,
    /// CH-8: 印に書いた前のグラフ。
    ChartPrevSaved,
    /// CH-8: 印に書いた次のグラフ。
    ChartNextSaved,
    /// CH-5: 折れ線の累積を切り替える。
    ChartCumulative,
    /// CH-4: 積み上げ棒の割合を切り替える。
    ChartPercent,
    /// condition.digit-keys: 数字のキー(`key`)を書いた名前の条件を入れ切りする。
    Cond1,
    Cond2,
    Cond3,
    Cond4,
    Cond5,
    Cond6,
    Cond7,
    Cond8,
    Cond9,
    /// navigation.expr-filter: 式で絞り込む(パレット)。
    ExprFilter,
    /// notice.focus: 通知の欄へ移る。
    FocusNotice,
    // vim モード(screen.vim-*。vim.rs)。入力の欄のノーマルのモードの動き・挿入への移り・消す・替える。
    WordNext,
    WordPrev,
    WordEnd,
    Insert,
    Append,
    InsertStart,
    AppendEnd,
    DeleteWord,
    DeleteWordBack,
    DeleteToEnd,
    ChangeWord,
    ChangeToEnd,
    ChangeLine,
    /// screen.vim-paste: mdgrid の中で最後に写した値を入れる。
    Paste,
    /// screen.vim-repeat: 直前に1つのセルに入れた値を、選んでいる行の同じ列にもう一度入れる。
    Repeat,
    /// navigation.across-option: ワークスペースを横断して探す(パレットだけ。設定の `[search] across` のときだけ出す)。
    AcrossSearch,
    /// cli.session-screen-save: 今の表示を名前を付けたセッションとして保存する(パレットから)。
    SaveSession,
    /// routine.screen-create: 来ているルーチンの回を作る(表の `r`・パレット・下の帯の知らせ。tbd~routine.offer-key)。
    RoutineRuns,
    /// ai.proposal-notice: AI の案を並べて、入れるか捨てる。
    AiProposals,
    /// ai.ask-run: 選んだ行を AI に渡して頼む(答えは案になる)。
    AiAsk,
    /// cli.recent-list: 最近開いた表の一覧を出して開く(パレット)。
    OpenRecent,
    /// workspace.switch-open: お気に入りのワークスペースの切り替えの一覧を開く。
    WsSwitch,
    /// workspace.favorite-mark: お気に入りに入れる・外す(パレットの今のワークスペース。切り替えの一覧では今いる所を入れる)。
    WsFavorite,
    /// workspace.switch-keys: 切り替えの一覧で、その番号(1〜9)の項目を選ぶ。名前は番号ごと(`choose_3`)。
    Choose(u8),
    // 縦に並べる(stack.*。stack.rs)。表の間の移りと高さは `Ctrl+w` の前置き(tbd~stack.window-keys)。
    /// stack.add: 今の範囲の表を選んで、今の表の下に並べる(パレットから)。
    StackAdd,
    /// stack.close: 選んでいる表を並べた表から外す。
    StackClose,
    /// stack.focus: 下・上の表へ移る。
    StackDown,
    StackUp,
    /// stack.resize: 選んでいる表を1行高く・低く。
    StackGrow,
    StackShrink,
    /// stack.page-save: 並べた形に名前を付けて、今のワークスペースのページとして残す(パレットから)。
    PageSave,
    /// keyboard.changes-notice: 既定のキーの変更の一覧を開く(パレットから)。
    KeyChanges,
    /// keyboard.reach-every-mode: 画面の型のメニュー(ヘッダーの右の端のボタン)をキーで開く。
    ScreenMenu,
}

/// `Choose(0)`〜`Choose(9)` の名前(動作ごとに違う名前。workspace.switch-keys。0 は workspace.switch-origin-key)。
const CHOOSE: [&str; 10] = [
    "choose_0", "choose_1", "choose_2", "choose_3", "choose_4", "choose_5", "choose_6", "choose_7",
    "choose_8", "choose_9",
];

/// `GoToSection(1)`〜`GoToSection(9)` の名前(動作ごとに違う名前。SR-14・SR-13)。
const GO_TO_SECTION: [&str; 9] = [
    "go_to_section_1",
    "go_to_section_2",
    "go_to_section_3",
    "go_to_section_4",
    "go_to_section_5",
    "go_to_section_6",
    "go_to_section_7",
    "go_to_section_8",
    "go_to_section_9",
];

impl Action {
    /// パレットで探す動作の名前(SR-14。英語の小文字)。
    pub fn name(self) -> &'static str {
        match self {
            Action::Up => "up",
            Action::Down => "down",
            Action::Left => "left",
            Action::Right => "right",
            Action::FirstColumn => "first_column",
            Action::LastColumn => "last_column",
            Action::PageUp => "page_up",
            Action::PageDown => "page_down",
            Action::Top => "top",
            Action::Bottom => "bottom",
            Action::NextCell => "next_cell",
            Action::PrevCell => "prev_cell",
            Action::Edit => "edit",
            Action::Clear => "clear",
            Action::Undo => "undo",
            Action::Redo => "redo",
            Action::Save => "save",
            Action::Quit => "quit",
            Action::CancelLoad => "cancel_load",
            Action::Commit => "commit",
            Action::Cancel => "cancel",
            Action::Revert => "revert",
            Action::ClearInput => "clear_input",
            Action::CommitNext => "commit_next",
            Action::CommitPrev => "commit_prev",
            Action::CursorLeft => "cursor_left",
            Action::CursorRight => "cursor_right",
            Action::CursorHome => "cursor_home",
            Action::CursorEnd => "cursor_end",
            Action::DeleteBack => "delete_back",
            Action::DeleteForward => "delete_forward",
            Action::ListUp => "list_up",
            Action::ListDown => "list_down",
            Action::Today => "today",
            Action::PrevMonth => "prev_month",
            Action::NextMonth => "next_month",
            Action::PrevYear => "prev_year",
            Action::NextYear => "next_year",
            Action::TimeFocus => "time_focus",
            Action::SaveAll => "save_all",
            Action::Back => "back",
            Action::NextFile => "next_file",
            Action::PrevFile => "prev_file",
            Action::ApplySettings => "apply_settings",
            Action::NextNote => "next_note",
            Action::PrevNote => "prev_note",
            Action::Overwrite => "overwrite",
            Action::DiscardRow => "discard_row",
            Action::QuitSave => "quit_save",
            Action::QuitDiscard => "quit_discard",
            Action::Help => "help",
            Action::Palette => "palette",
            Action::Close => "close",
            Action::Run => "run",
            Action::OpenEditor => "open_editor",
            Action::Copy => "copy",
            Action::CopyRow => "copy_row",
            Action::CopyFile => "copy_file",
            Action::PrevView => "prev_view",
            Action::NextView => "next_view",
            Action::Narrower => "narrow_column",
            Action::Wider => "widen_column",
            Action::NarrowerNote => "narrow_note_column",
            Action::WiderNote => "widen_note_column",
            Action::AutoWidth => "auto_width",
            Action::HalfPageDown => "half_page_down",
            Action::HalfPageUp => "half_page_up",
            Action::Search => "search",
            Action::SearchNext => "search_next",
            Action::SearchPrev => "search_prev",
            Action::QuickFilter => "quick_filter",
            Action::Mark => "mark_row",
            Action::Visual => "select_range",
            Action::ExtendUp => "extend_up",
            Action::ExtendDown => "extend_down",
            Action::SelectAll => "select_all",
            Action::Escape => "clear_selection",
            Action::HighlightSame => "highlight_same",
            Action::FilterSame => "filter_same",
            Action::NextProblem => "next_problem",
            Action::PrevProblem => "prev_problem",
            Action::ProblemsOnly => "problems_only",
            Action::Sort => "sort_column",
            Action::HideColumn => "hide_column",
            Action::ShowColumn => "show_column",
            Action::AddColumn => "add_column",
            Action::RenameKey => "rename_key",
            Action::RegexReplace => "regex_replace",
            Action::RuleRewrite => "rule_rewrite",
            Action::FilterBack => "filter_back",
            Action::RenameNote => "rename_note",
            Action::DeleteNote => "delete_note",
            Action::RestoreNote => "restore_note",
            Action::DeleteKey => "delete_key",
            Action::ColumnType => "column_type",
            Action::MoveColumnLeft => "move_column_left",
            Action::MoveColumnRight => "move_column_right",
            Action::Freeze => "freeze_columns",
            Action::Detail => "detail",
            Action::ViewSettings => "view_settings",
            Action::FocusChips => "focus_chips",
            Action::NextSection => "next_section",
            Action::PrevSection => "prev_section",
            Action::GoToSection(n) => GO_TO_SECTION
                .get(usize::from(n).wrapping_sub(1))
                .copied()
                .unwrap_or("go_to_section"),
            Action::Toggle => "toggle",
            Action::MoveItemUp => "move_item_up",
            Action::MoveItemDown => "move_item_down",
            Action::RemoveItem => "remove_item",
            Action::ExportBase => "export_base",
            Action::ExportTable => "export_table",
            Action::Cond1 => "condition_1",
            Action::Cond2 => "condition_2",
            Action::Cond3 => "condition_3",
            Action::Cond4 => "condition_4",
            Action::Cond5 => "condition_5",
            Action::Cond6 => "condition_6",
            Action::Cond7 => "condition_7",
            Action::Cond8 => "condition_8",
            Action::Cond9 => "condition_9",
            Action::ExprFilter => "expr_filter",
            Action::FocusNotice => "notice",
            Action::SortMenu => "sort_menu",
            Action::FilterMenu => "filter_menu",
            Action::SetDefaultView => "set_default_view",
            Action::OpenPlace => "open_place",
            Action::RegisterPlace => "register_place",
            Action::OpenLink => "open_link",
            Action::LinkedRows => "linked_rows",
            Action::RelationMap => "relation_map",
            Action::ToggleTree => "toggle_tree",
            Action::FoldAll => "fold_all",
            Action::WsNew => "workspace_new",
            Action::WsAdd => "workspace_add",
            Action::WsRemove => "workspace_remove",
            Action::WsOpen => "workspace_open",
            Action::WsDrawer => "workspace_drawer",
            Action::StarterNew => "starter_new",
            Action::ImportBase => "import_base",
            Action::NewNote => "new_note",
            Action::NewChildNote => "new_child_note",
            Action::CreateNote => "create_note",
            Action::CreateNoteEdit => "create_note_edit",
            Action::Menu => "action_menu",
            Action::Freq => "frequency",
            Action::TreeView => "tree_view",
            Action::OpenUrl => "open_url",
            Action::GanttView => "gantt_view",
            Action::ZoomIn => "zoom_in",
            Action::ZoomOut => "zoom_out",
            Action::GanttRange => "gantt_range",
            Action::BarEarlier => "bar_earlier",
            Action::BarLater => "bar_later",
            Action::BarLonger => "bar_longer",
            Action::BarShorter => "bar_shorter",
            Action::KanbanView => "kanban_view",
            Action::MoveCardLeft => "move_card_left",
            Action::MoveCardRight => "move_card_right",
            Action::MoveCardLeftStay => "move_card_left_stay",
            Action::MoveCardRightStay => "move_card_right_stay",
            Action::TreeMoveRow => "tree_move_row",
            Action::ChartView => "chart_view",
            Action::ChartKindNext => "chart_kind_next",
            Action::ChartKindPrev => "chart_kind_prev",
            Action::ChartX => "chart_x",
            Action::ChartY => "chart_y",
            Action::ChartAgg => "chart_agg",
            Action::ChartBy => "chart_by",
            Action::ChartFiner => "chart_finer",
            Action::ChartCoarser => "chart_coarser",
            Action::ChartPrevSaved => "chart_prev_saved",
            Action::ChartNextSaved => "chart_next_saved",
            Action::ChartCumulative => "chart_cumulative",
            Action::ChartPercent => "chart_percent",
            Action::WordNext => "word_next",
            Action::WordPrev => "word_prev",
            Action::WordEnd => "word_end",
            Action::Insert => "insert",
            Action::Append => "append",
            Action::InsertStart => "insert_start",
            Action::AppendEnd => "append_end",
            Action::DeleteWord => "delete_word",
            Action::DeleteWordBack => "delete_word_back",
            Action::DeleteToEnd => "delete_to_end",
            Action::ChangeWord => "change_word",
            Action::ChangeToEnd => "change_to_end",
            Action::ChangeLine => "change_line",
            Action::Paste => "paste",
            Action::Repeat => "repeat",
            Action::AcrossSearch => "across_search",
            Action::SaveSession => "save_session",
            Action::OpenRecent => "open_recent",
            Action::RoutineRuns => "routine_runs",
            Action::AiProposals => "ai_proposals",
            Action::AiAsk => "ai_ask",
            Action::WsSwitch => "workspace_switch",
            Action::WsFavorite => "workspace_favorite",
            Action::Choose(n) => CHOOSE.get(usize::from(n)).copied().unwrap_or("choose"),
            Action::StackAdd => "stack_add",
            Action::StackClose => "stack_close",
            Action::StackDown => "stack_down",
            Action::StackUp => "stack_up",
            Action::StackGrow => "stack_grow",
            Action::StackShrink => "stack_shrink",
            Action::PageSave => "page_save",
            Action::KeyChanges => "key_changes",
            Action::ScreenMenu => "screen_menu",
        }
    }

    /// 表の選んでいる行・セルに効く動作。表でない画面の型(ガント・カンバン)からパレットで選んだとき、その画面で
    /// 選んでいる行を表で選べなければしない(表の別の行に効かせない)。ほかの動作(終わる・探す・絞る・画面の型の
    /// 切り替え・新しいノート・列の操作など)は表の今の行のまま効かせる。
    pub const ROW_TARGET: &[Action] = &[
        Action::Edit,
        Action::Clear,
        Action::Copy,
        Action::CopyRow,
        Action::CopyFile,
        Action::OpenEditor,
        Action::Mark,
        Action::Visual,
        Action::ExtendUp,
        Action::ExtendDown,
        Action::HighlightSame,
        Action::FilterSame,
        Action::RenameNote,
        Action::DeleteNote,
        Action::OpenLink,
        Action::LinkedRows,
        Action::ToggleTree,
        Action::NewChildNote,
        Action::Menu,
        Action::Detail,
        Action::OpenUrl,
        // screen.vim-paste・screen.vim-repeat: 選んでいるセル・行に入れる。
        Action::Paste,
        Action::Repeat,
    ];

    /// SC-17: ノートだけの動作(行がノートでない表(CSV など)では出さず、キーでも断る)。
    pub const NOTE_ONLY: &[Action] = &[
        Action::OpenEditor,
        Action::CopyFile,
        Action::RenameNote,
        Action::DeleteNote,
        Action::RestoreNote,
        Action::RenameKey,
        Action::DeleteKey,
        Action::AddColumn,
        Action::OpenLink,
        Action::LinkedRows,
        Action::RelationMap,
        Action::ToggleTree,
        Action::NewChildNote,
        Action::ExportBase,
    ];

    /// condition.digit-keys: 数字のキーの動作の数字(1〜9)。
    pub fn cond_digit(self) -> Option<u8> {
        const DIGITS: [Action; 9] = [
            Action::Cond1,
            Action::Cond2,
            Action::Cond3,
            Action::Cond4,
            Action::Cond5,
            Action::Cond6,
            Action::Cond7,
            Action::Cond8,
            Action::Cond9,
        ];
        DIGITS.iter().position(|a| *a == self).map(|i| i as u8 + 1)
    }

    /// 動作を名前(`Action::name`)で引く(SR-13 の設定)。表にある動作だけ。
    /// 動作を名前(`Action::name`)で引く(SR-13 の設定)。表(vim モードのキーの表を含む)にある動作だけ。
    pub fn by_name(name: &str) -> Option<Action> {
        defaults().map(|b| b.action).find(|a| a.name() == name)
    }
}

/// キーの表の1行。`key` はキーの名前(`key_name` の形)。前置きのあるキーは空白で区切る(`g g`)。
#[derive(Debug, Clone)]
pub struct Binding {
    pub mode: Mode,
    pub key: &'static str,
    pub action: Action,
    /// 表示名の日本語(下の帯・ヘルプ)。既定の表では `msg` の日本語と同じ。
    pub label: &'static str,
    /// ヘルプの節(SR-5)の日本語(節をまとめる鍵にも使う)。既定の表では `section_msg` の日本語と同じ。
    pub section: &'static str,
    /// 下の帯での順位。0 は出さない。小さいほど先。
    pub rank: u8,
    /// 表示名の文言(SR-23)。日本語では `label` を、ほかの言語ではこの文言を出す。
    pub msg: Msg,
    /// 節の文言(SR-23)。日本語では `section` を、ほかの言語ではこの文言を出す。
    pub section_msg: Msg,
}

impl Binding {
    /// 今の言語の表示名(下の帯・ヘルプ・パレット)。
    pub fn text(&self) -> &'static str {
        shown(self.label, self.msg)
    }

    /// 今の言語の節の名前(ヘルプ)。
    pub fn section_text(&self) -> &'static str {
        shown(self.section, self.section_msg)
    }
}

/// 日本語なら表の日本語(`ja`。表の写しで書き換えた名前も含む)、ほかの言語なら文言の表から。
fn shown(ja: &'static str, msg: Msg) -> &'static str {
    let lang = i18n::current();
    if lang == Lang::Ja {
        ja
    } else {
        msg.get(lang)
    }
}

const fn b(key: &'static str, action: Action, msg: Msg, section: Msg, rank: u8) -> Binding {
    m(Mode::Table, key, action, msg, section, rank)
}

const fn m(
    mode: Mode,
    key: &'static str,
    action: Action,
    msg: Msg,
    section: Msg,
    rank: u8,
) -> Binding {
    Binding {
        mode,
        key,
        action,
        label: msg.ja(),
        section: section.ja(),
        rank,
        msg,
        section_msg: section,
    }
}

const MOVE: Msg = Msg::SecMove;
const EDIT: Msg = Msg::SecEdit;
const FILE: Msg = Msg::SecFile;
const INPUT: Msg = Msg::SecInput;
const REVIEW: Msg = Msg::SecReview;
const QUIT: Msg = Msg::SecQuit;
const FIND: Msg = Msg::SecFind;
const OUTSIDE: Msg = Msg::SecOutside;
const IN_HELP: Msg = Msg::SecInHelp;
const IN_PALETTE: Msg = Msg::SecInPalette;
const SHAPE: Msg = Msg::SecShape;
const SEARCH: Msg = Msg::SecSearch;
const SELECT: Msg = Msg::SecSelect;
const IN_PROMPT: Msg = Msg::SecInPrompt;
const IN_DETAIL: Msg = Msg::SecInDetail;
const IN_SETTINGS: Msg = Msg::SecInSettings;
const IN_CHIPS: Msg = Msg::SecInChips;
const IN_NOTICE: Msg = Msg::SecInNotice;
const IN_PICK: Msg = Msg::SecInPick;
const NATIVE: Msg = Msg::SecNative;
const NOTE: Msg = Msg::SecNote;
const IN_MENU: Msg = Msg::SecInMenu;
const IN_FREQ: Msg = Msg::SecInFreq;
const IN_SORTS: Msg = Msg::SecInSorts;
const IN_RELMAP: Msg = Msg::SecInRelMap;
const IN_DRAWER: Msg = Msg::SecInDrawer;
const IN_SCREEN_MENU: Msg = Msg::SecInScreenMenu;
const IN_COLUMN_TYPE: Msg = Msg::SecInColumnType;
const IN_FILTERS: Msg = Msg::SecInFilters;
const IN_TREE: Msg = Msg::SecInTree;
const IN_GANTT: Msg = Msg::SecInGantt;
const IN_KANBAN: Msg = Msg::SecInKanban;
const IN_CHART: Msg = Msg::SecInChart;
const IN_INPUT_NORMAL: Msg = Msg::SecInInputNormal;
const IN_SWITCH: Msg = Msg::SecInSwitch;
const STACK: Msg = Msg::SecStack;
const IN_KEY_CHANGES: Msg = Msg::SecInKeyChanges;

/// パレットのコマンド(BV-19・CE-25)。キーの無い動作と、キーを外してもパレットから使える動作。
/// パレットの候補とヘルプはこの表からも作る。読むだけ(WB-15)では書くコマンドなので出さない
/// (キーの表にある同じ動作も、ヘルプとパレットに出さない)。
#[derive(Debug, Clone, Copy)]
pub struct Command {
    pub action: Action,
    /// 表示名の日本語(`msg` の日本語)。
    pub label: &'static str,
    /// 節の日本語(`section_msg` の日本語)。
    pub section: &'static str,
    /// 表示名の文言(SR-23)。
    pub msg: Msg,
    /// 節の文言(SR-23)。
    pub section_msg: Msg,
}

impl Command {
    /// 今の言語の表示名(ヘルプ・パレット)。
    pub fn text(&self) -> &'static str {
        shown(self.label, self.msg)
    }

    /// 今の言語の節の名前(ヘルプ)。
    pub fn section_text(&self) -> &'static str {
        shown(self.section, self.section_msg)
    }
}

const fn cmd(action: Action, msg: Msg, section: Msg) -> Command {
    Command {
        action,
        label: msg.ja(),
        section: section.ja(),
        msg,
        section_msg: section,
    }
}

pub const COMMANDS: &[Command] = &[
    cmd(Action::ExportBase, Msg::CmdExportBase, NATIVE),
    cmd(Action::ImportBase, Msg::CmdImportBase, NATIVE),
    // NV-25: 今のビューを既定のビューにする(views.toml に書くので読むだけでは出さない)。
    cmd(Action::SetDefaultView, Msg::CmdSetDefaultView, NATIVE),
    // OUT-2: 画面の表の書き出し(既定のキーなし。パレットから)。
    cmd(Action::ExportTable, Msg::CmdExportTable, OUTSIDE),
    // navigation.expr-filter: 式で絞り込む。
    cmd(Action::ExprFilter, Msg::CmdExprFilter, SEARCH),
    // CE-29: キーの名前の変更と削除(既定のキーなし。パレットと操作の一覧から)。
    cmd(Action::RenameKey, Msg::CmdRenameKey, SHAPE),
    cmd(Action::DeleteKey, Msg::CmdDeleteKey, SHAPE),
    // cell-edit.regex-replace: 正規表現で置き換える(既定のキーなし。パレットと操作の一覧から)。
    cmd(Action::RegexReplace, Msg::CmdRegexReplace, EDIT),
    // routine.rule-rewrite: 決まりを画面の言語の形に書き直す(既定のキーなし。パレットと操作の一覧から)。
    cmd(Action::RuleRewrite, Msg::CmdRuleRewrite, EDIT),
    // CE-34: ノートの名前の変更(既定のキーなし。パレットと操作の一覧から)。
    cmd(Action::RenameNote, Msg::CmdRenameNote, NOTE),
    // cell-edit.delete-note-menu・cell-edit.trash-restore-list: ノートをごみ箱へ動かす・ごみ箱から戻す(既定のキーなし)。
    cmd(Action::DeleteNote, Msg::CmdDeleteNote, NOTE),
    cmd(Action::RestoreNote, Msg::CmdRestoreNote, NOTE),
    // CE-25: 新しいノートはキー(既定 `a`)もあるが、割り当て直して外してもパレットから始められるように。
    cmd(Action::NewNote, Msg::KeyNewNote, NOTE),
    // ST-5: スターターから台帳を作る(ファイルを書くので読むだけでは出さない)。
    cmd(Action::StarterNew, Msg::CmdStarterNew, FILE),
];

/// ノートを書かないパレットのコマンド(既定のキーなし)。`COMMANDS` と違い読むだけ(WB-15)でも出す:
/// 登録した表(CLI-18・CLI-19)と、リレーションをたどる操作(REL-4・REL-5)。
pub const READ_COMMANDS: &[Command] = &[
    // CE-35: 列の型を選び直す(既定のキーは表の `t`。ノートは書かないので読むだけの起動でも。パレット・操作の一覧・
    // 見出しの型の印から)。
    cmd(Action::ColumnType, Msg::CmdColumnType, SHAPE),
    cmd(Action::OpenPlace, Msg::PlaceOpen, FILE),
    // NV-30: 問題のある行だけ(既定のキーは表の `E`。下の帯の問題の数のクリックでも)。
    cmd(Action::ProblemsOnly, Msg::CmdProblemsOnly, SEARCH),
    // NV-24: 並べ替えの窓(キー `S` を外しても、検索の欄を隠しても開けるように)。
    cmd(Action::SortMenu, Msg::CmdSortMenu, SHAPE),
    // NV-29: 絞り込みの窓(キー `|` を外しても、検索の欄を隠しても開けるように)。
    cmd(Action::FilterMenu, Msg::CmdFilterMenu, SHAPE),
    cmd(Action::RegisterPlace, Msg::PlaceRegister, FILE),
    // cli.session-screen-save: 今の表示をセッションとして保存する(sessions.toml だけを書き、ノートは書かない)。
    cmd(Action::SaveSession, Msg::CmdSaveSession, FILE),
    cmd(Action::OpenLink, Msg::CmdOpenLink, FIND),
    cmd(Action::LinkedRows, Msg::CmdLinkedRows, FIND),
    // TR-5: 行の URL を開く(表では `O`、木の中では `o`。キーを外しても、パレットと操作の一覧から使える)。
    cmd(Action::OpenUrl, Msg::CmdOpenUrl, OUTSIDE),
    // output.copy-file: 選んだ行のノートのファイルの中身をコピーする(ノートは書かないので読むだけの起動でも)。
    cmd(Action::CopyFile, Msg::CmdCopyFile, OUTSIDE),
    // GA-2: ガントの画面(画面の型のメニューとパレットからも)。
    cmd(Action::GanttView, Msg::CmdGanttView, FIND),
    // KB-2: カンバンの画面(画面の型のメニューとパレットからも)。
    cmd(Action::KanbanView, Msg::CmdKanbanView, FIND),
    // CH-2: グラフの画面(画面の型のメニューとパレットからも)。
    cmd(Action::ChartView, Msg::CmdChartView, FIND),
    // WS-2: ワークスペース(ノートを書かない。workspaces.toml だけ)。
    cmd(Action::WsNew, Msg::CmdWsNew, FILE),
    cmd(Action::WsAdd, Msg::CmdWsAdd, FILE),
    cmd(Action::WsRemove, Msg::CmdWsRemove, FILE),
    cmd(Action::WsOpen, Msg::CmdWsOpen, FILE),
    cmd(Action::WsDrawer, Msg::CmdWsDrawer, FILE),
    // navigation.across-option: ワークスペースを横断して探す(ノートを書かない。設定の `[search] across` が偽なら、
    // パレットとヘルプに出さない。`App::command_shown`)。
    cmd(Action::AcrossSearch, Msg::CmdAcrossSearch, SEARCH),
    // cli.recent-list・workspace.switch-open・workspace.favorite-mark: ノートを書かない(覚えた表は見た目の状態の
    // 置き場、お気に入りは workspaces.toml)ので、読むだけの起動でも。
    cmd(Action::OpenRecent, Msg::CmdOpenRecent, FILE),
    cmd(Action::WsSwitch, Msg::CmdWsSwitch, FILE),
    cmd(Action::WsFavorite, Msg::CmdWsFavorite, FILE),
    // stack.add・stack.close・stack.page-save: 縦に並べる(ノートは書かない。ページは workspaces.toml か印に書く)。
    cmd(Action::StackAdd, Msg::CmdStackAdd, STACK),
    cmd(Action::StackClose, Msg::KeyStackClose, STACK),
    cmd(Action::PageSave, Msg::CmdPageSave, STACK),
    // routine.screen-create・routine.readonly: ルーチンの回を作る。ノートを書くが、書くコマンドの表(`COMMANDS`)に置くと、
    // その全部が既定の設定でパレットとヘルプに出ることを確かめる main の試験が落ちる(reverse-run)ので、ここに置く。
    // ルーチンの表が無いときと読むだけの起動では、パレットとヘルプに出さない(`App::command_shown`)。
    cmd(Action::RoutineRuns, Msg::CmdRoutineRuns, NOTE),
    // ai.proposal-notice: AI の案を並べる(ためる変更にするだけで書かない。案が無いときと読むだけの起動では出さない)。
    cmd(Action::AiProposals, Msg::CmdAiProposals, NOTE),
    // ai.ask-run: AI に頼む(答えは案になり、ノートは書かない。`ask.command` が無いときと読むだけの起動では出さない)。
    cmd(Action::AiAsk, Msg::CmdAiAsk, NOTE),
    // keyboard.changes-notice: 既定のキーの変更の一覧(何も書かない。起動の知らせの窓にキーだけで着けるように)。
    cmd(Action::KeyChanges, Msg::CmdKeyChanges, FILE),
];

/// パレットとヘルプに出すキーの無いコマンド(読むだけなら書くコマンドを除く)。
pub fn commands(readonly: bool) -> impl Iterator<Item = &'static Command> {
    let writes: &'static [Command] = if readonly { &[] } else { COMMANDS };
    writes.iter().chain(READ_COMMANDS)
}

/// 既定のキー(SR-13・SR-16・SR-18・WB-10・BV-16)。
pub const BINDINGS: &[Binding] = &[
    b("k", Action::Up, Msg::KeyUp, MOVE, 0),
    b("Up", Action::Up, Msg::KeyUp, MOVE, 0),
    b("j", Action::Down, Msg::KeyDown, MOVE, 0),
    b("Down", Action::Down, Msg::KeyDown, MOVE, 0),
    b("h", Action::Left, Msg::KeyLeft, MOVE, 0),
    b("Left", Action::Left, Msg::KeyLeft, MOVE, 0),
    b("l", Action::Right, Msg::KeyRight, MOVE, 0),
    b("Right", Action::Right, Msg::KeyRight, MOVE, 0),
    b("Home", Action::FirstColumn, Msg::KeyFirstColumn, MOVE, 0),
    b("0", Action::FirstColumn, Msg::KeyFirstColumn, MOVE, 0),
    b("End", Action::LastColumn, Msg::KeyLastColumn, MOVE, 0),
    b("$", Action::LastColumn, Msg::KeyLastColumn, MOVE, 0),
    b("PageUp", Action::PageUp, Msg::KeyPageUp, MOVE, 0),
    b("PageDown", Action::PageDown, Msg::KeyPageDown, MOVE, 0),
    b("Ctrl+u", Action::HalfPageUp, Msg::KeyHalfPageUp, MOVE, 0),
    b(
        "Ctrl+d",
        Action::HalfPageDown,
        Msg::KeyHalfPageDown,
        MOVE,
        0,
    ),
    b("g g", Action::Top, Msg::KeyFirstRow, MOVE, 0),
    b("G", Action::Bottom, Msg::KeyLastRow, MOVE, 0),
    b("Tab", Action::NextCell, Msg::KeyNextCell, MOVE, 0),
    b("Shift+Tab", Action::PrevCell, Msg::KeyPrevCell, MOVE, 0),
    b("Enter", Action::Edit, Msg::KeyEdit, EDIT, 1),
    b("Backspace", Action::Clear, Msg::KeyClear, EDIT, 2),
    b("Delete", Action::Clear, Msg::KeyClear, EDIT, 2),
    b("u", Action::Undo, Msg::KeyUndo, EDIT, 3),
    b("Ctrl+z", Action::Undo, Msg::KeyUndo, EDIT, 3),
    b("Ctrl+r", Action::Redo, Msg::KeyRedo, EDIT, 6),
    b("U", Action::Redo, Msg::KeyRedo, EDIT, 6),
    b("Ctrl+Shift+z", Action::Redo, Msg::KeyRedo, EDIT, 6),
    // CE-25・CE-27: 新しいノート(`n` は検索の次の一致なので既定は `a`。割り当て直せる)。
    b("a", Action::NewNote, Msg::KeyNewNote, EDIT, 0),
    // cell-edit.new-child-note: 選んだ行の子のノート(行の操作の窓とパレットからも)。
    b("c", Action::NewChildNote, Msg::KeyNewChildNote, EDIT, 0),
    b("Ctrl+s", Action::Save, Msg::KeySave, FILE, 5),
    b("q", Action::Quit, Msg::KeyQuit, FILE, 4),
    b("Ctrl+g", Action::CancelLoad, Msg::KeyCancelLoad, FILE, 0),
    // ヘルプとパレット(SR-5・SR-14・SR-16)
    b("?", Action::Help, Msg::KeyHelp, FIND, 7),
    b(":", Action::Palette, Msg::KeyCommands, FIND, 8),
    b("Ctrl+p", Action::Palette, Msg::KeyCommands, FIND, 8),
    // SR-24: その場の操作の一覧(セルの右クリックでも開く)。下の帯には出さない(順位 0)。
    b("x", Action::Menu, Msg::KeyActionMenu, FIND, 0),
    // エディタとコピー(SR-8・OUT-1)
    b("e", Action::OpenEditor, Msg::KeyOpenEditor, OUTSIDE, 0),
    b("y", Action::Copy, Msg::KeyCopyCell, OUTSIDE, 0),
    b("Ctrl+c", Action::Copy, Msg::KeyCopyCell, OUTSIDE, 0),
    b("Y", Action::CopyRow, Msg::KeyCopyRow, OUTSIDE, 0),
    // screen.open-url-key・TR-5: 選んだ行の URL を開く(木の画面の `o` と同じ動作。`o` はビューの設定なので Shift)。
    b("O", Action::OpenUrl, Msg::KeyOpenUrl, OUTSIDE, 0),
    // 表の形(BV-13・SR-3・NV-4)。見出しの行の Enter は開閉(SR-2。Enter の「編集」と同じ動作)。
    b("[", Action::PrevView, Msg::KeyPrevView, SHAPE, 0),
    b("]", Action::NextView, Msg::KeyNextView, SHAPE, 0),
    b("<", Action::Narrower, Msg::KeyNarrower, SHAPE, 0),
    b(">", Action::Wider, Msg::KeyWider, SHAPE, 0),
    // screen.note-column-key-width: ノートの欄は選べないので、幅のキーを別に持つ(境界のドラッグと同じ結果)。
    b("{", Action::NarrowerNote, Msg::KeyNarrowerNote, SHAPE, 0),
    b("}", Action::WiderNote, Msg::KeyWiderNote, SHAPE, 0),
    // screen.auto-width: 手で決めた幅(< > { } とドラッグ)を捨てる。
    b("=", Action::AutoWidth, Msg::KeyAutoWidth, SHAPE, 0),
    b("s", Action::Sort, Msg::KeySort, SHAPE, 0),
    // NV-24: 並べ替えの窓(検索の欄の右の「並べ替え」と同じ)。
    b("S", Action::SortMenu, Msg::CmdSortMenu, SHAPE, 0),
    // NV-29: 絞り込みの窓(検索の欄の右の「絞り込み」と同じ。`\` の検索の隣)。
    b("|", Action::FilterMenu, Msg::CmdFilterMenu, SHAPE, 0),
    // WS-8: 表の一覧の引き出し(ヘッダーの「ワークスペース」と同じ)。
    b("w", Action::WsDrawer, Msg::KeyWsDrawer, FILE, 0),
    b("-", Action::HideColumn, Msg::KeyHideColumn, SHAPE, 0),
    b("+", Action::ShowColumn, Msg::KeyShowColumn, SHAPE, 0),
    // REL-7・REL-8: 関係マップ(上の端のタブ・パレットからも)。
    b("R", Action::RelationMap, Msg::KeyRelationMap, FIND, 0),
    // TR-1: 木の画面(画面の型のメニューとパレットからも。窓を開かずに切り替える)。
    b("T", Action::TreeView, Msg::KeyTreeView, FIND, 0),
    // GA-2: ガントの画面(画面の型のメニューとパレットからも。窓を開かずに切り替える)。
    b("C", Action::GanttView, Msg::KeyGanttView, FIND, 0),
    // KB-2: カンバンの画面(画面の型のメニューとパレットからも。窓を開かずに切り替える)。
    b("B", Action::KanbanView, Msg::KeyKanbanView, FIND, 0),
    // CH-2: グラフの画面(画面の型のメニューとパレットからも。窓を開かずに切り替える)。
    b("P", Action::ChartView, Msg::KeyChartView, FIND, 0),
    b("Z", Action::ToggleTree, Msg::KeyToggleTree, SHAPE, 0),
    // navigation.fold-all: 全部畳む・全部開く(1つずつ畳まなくてよいように)。
    // `z` は、設定で前置きのキー(`z z` など)に使う人がいるので取らない。
    b("_", Action::FoldAll, Msg::KeyFoldAll, SHAPE, 0),
    b("A", Action::AddColumn, Msg::KeyAddColumn, SHAPE, 0),
    b(
        "H",
        Action::MoveColumnLeft,
        Msg::KeyMoveColumnLeft,
        SHAPE,
        0,
    ),
    b(
        "L",
        Action::MoveColumnRight,
        Msg::KeyMoveColumnRight,
        SHAPE,
        0,
    ),
    b("F", Action::Freeze, Msg::KeyFreeze, SHAPE, 0),
    // 検索と絞り込み(NV-1・NV-2・NV-8・SR-13・SR-18)
    b("/", Action::Search, Msg::KeySearch, SEARCH, 0),
    b("n", Action::SearchNext, Msg::KeySearchNext, SEARCH, 0),
    b("N", Action::SearchPrev, Msg::KeySearchPrev, SEARCH, 0),
    b("\\", Action::QuickFilter, Msg::KeyQuickFilter, SEARCH, 0),
    b("*", Action::HighlightSame, Msg::KeyHighlightSame, SEARCH, 0),
    b(",", Action::FilterSame, Msg::KeyFilterSame, SEARCH, 0),
    // navigation.filter-stack: 絞り込みを1段戻す(vim の「前の位置へ戻る」。表では空いていたキー)。
    b("Ctrl+o", Action::FilterBack, Msg::KeyFilterBack, SEARCH, 0),
    // NV-30: 次・前の問題(型か決まりに合わない値。CV-9)。
    b("!", Action::NextProblem, Msg::KeyNextProblem, SEARCH, 0),
    b("@", Action::PrevProblem, Msg::KeyPrevProblem, SEARCH, 0),
    // NV-9: 選んでいる列の値の頻度表(選んだ値で絞る)。
    b("%", Action::Freq, Msg::KeyFrequency, SEARCH, 0),
    // condition.digit-keys: 数字のキーを書いた名前の条件の入れ切り(条件の無い数字はヘルプにも出さない)。
    b("1", Action::Cond1, Msg::KeyCondition, SEARCH, 0),
    b("2", Action::Cond2, Msg::KeyCondition, SEARCH, 0),
    b("3", Action::Cond3, Msg::KeyCondition, SEARCH, 0),
    b("4", Action::Cond4, Msg::KeyCondition, SEARCH, 0),
    b("5", Action::Cond5, Msg::KeyCondition, SEARCH, 0),
    b("6", Action::Cond6, Msg::KeyCondition, SEARCH, 0),
    b("7", Action::Cond7, Msg::KeyCondition, SEARCH, 0),
    b("8", Action::Cond8, Msg::KeyCondition, SEARCH, 0),
    b("9", Action::Cond9, Msg::KeyCondition, SEARCH, 0),
    // notice.focus: 通知の欄へ移る(tbd~notice.focus-key。仮に m)。
    b("m", Action::FocusNotice, Msg::KeyFocusNotice, SEARCH, 0),
    // 選択と詳細(NV-5・NV-6・SR-16・SR-18)
    b("Space", Action::Mark, Msg::KeyMark, SELECT, 0),
    b("v", Action::Visual, Msg::KeyVisual, SELECT, 0),
    b("Shift+Up", Action::ExtendUp, Msg::KeyExtendUp, SELECT, 0),
    b(
        "Shift+Down",
        Action::ExtendDown,
        Msg::KeyExtendDown,
        SELECT,
        0,
    ),
    b("Ctrl+a", Action::SelectAll, Msg::KeySelectAll, SELECT, 0),
    b("Esc", Action::Escape, Msg::KeyEscape, SELECT, 0),
    b("K", Action::Detail, Msg::KeyDetail, SELECT, 0),
    // ビューの設定と帯(NV-13・NV-16・NV-22)
    b("o", Action::ViewSettings, Msg::KeyViewSettings, SHAPE, 0),
    b("f", Action::FocusChips, Msg::KeyFocusChips, SHAPE, 0),
    // stack.focus・stack.close・stack.resize: 縦に並べた表の間を移る・閉じる・高さを変える(vim の窓の操作に
    // 合わせた `Ctrl+w` の前置き。tbd~stack.window-keys の仮)。
    b("Ctrl+w j", Action::StackDown, Msg::KeyStackDown, STACK, 0),
    b("Ctrl+w k", Action::StackUp, Msg::KeyStackUp, STACK, 0),
    b("Ctrl+w c", Action::StackClose, Msg::KeyStackClose, STACK, 0),
    b("Ctrl+w +", Action::StackGrow, Msg::KeyStackGrow, STACK, 0),
    b(
        "Ctrl+w -",
        Action::StackShrink,
        Msg::KeyStackShrink,
        STACK,
        0,
    ),
    // 編集(CE-1・CE-11・SR-16)。文字のキーは割り当てない(入力に使う)。
    m(
        Mode::Edit,
        "Enter",
        Action::Commit,
        Msg::KeyCommit,
        INPUT,
        1,
    ),
    m(Mode::Edit, "Esc", Action::Cancel, Msg::KeyCancel, INPUT, 2),
    m(
        Mode::Edit,
        "Tab",
        Action::CommitNext,
        Msg::KeyCommitNext,
        INPUT,
        3,
    ),
    m(
        Mode::Edit,
        "Shift+Tab",
        Action::CommitPrev,
        Msg::KeyCommitPrev,
        INPUT,
        4,
    ),
    m(
        Mode::Edit,
        "Ctrl+r",
        Action::Revert,
        Msg::KeyRevert,
        INPUT,
        5,
    ),
    m(
        Mode::Edit,
        "Ctrl+u",
        Action::ClearInput,
        Msg::KeyClearInput,
        INPUT,
        0,
    ),
    // 候補のリスト(CE-3)。文字・BS・←→ を打つと自由入力に切り替わる。
    // 日付のカレンダー(CE-21)が出ているときは、↑↓ で1週、←→ で1日を動かす。
    m(
        Mode::Edit,
        "Up",
        Action::ListUp,
        Msg::KeyListUpWeek,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Down",
        Action::ListDown,
        Msg::KeyListDownWeek,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Ctrl+p",
        Action::ListUp,
        Msg::KeyListUpWeek,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Ctrl+n",
        Action::ListDown,
        Msg::KeyListDownWeek,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Left",
        Action::CursorLeft,
        Msg::KeyLeftDay,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Right",
        Action::CursorRight,
        Msg::KeyRightDay,
        INPUT,
        0,
    ),
    // 日付の入力(CE-21)。文字1つのキーは入力に使うので Ctrl と PageUp・PageDown。
    m(
        Mode::Edit,
        "PageUp",
        Action::PageUp,
        Msg::KeyDatePrevMonth,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "PageDown",
        Action::PageDown,
        Msg::KeyDateNextMonth,
        INPUT,
        0,
    ),
    // CE-23・CE-24: PageUp・PageDown の無いキーボードでも月と年を飛ばせるように Shift+矢印。
    // カレンダーが出ていなければ ←→・↑↓ と同じなので、表示名も ←→・↑↓ の形(「左・前の日」)にそろえる。
    m(
        Mode::Edit,
        "Shift+Left",
        Action::PrevMonth,
        Msg::KeyLeftMonth,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Shift+Right",
        Action::NextMonth,
        Msg::KeyRightMonth,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Shift+Up",
        Action::PrevYear,
        Msg::KeyListUpYear,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Shift+Down",
        Action::NextYear,
        Msg::KeyListDownYear,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Ctrl+t",
        Action::Today,
        Msg::KeyDateToday,
        INPUT,
        0,
    ),
    // CE-30・CE-31: 日時のカレンダーの時刻の欄(Tab は確定して右へ、Ctrl+t は今日なので Ctrl+o)。
    m(
        Mode::Edit,
        "Ctrl+o",
        Action::TimeFocus,
        Msg::KeyTimeFocus,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Ctrl+d",
        Action::Clear,
        Msg::KeyDateClear,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Home",
        Action::CursorHome,
        Msg::KeyCursorHome,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "End",
        Action::CursorEnd,
        Msg::KeyCursorEnd,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Backspace",
        Action::DeleteBack,
        Msg::KeyDeleteBack,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Delete",
        Action::DeleteForward,
        Msg::KeyDeleteForward,
        INPUT,
        0,
    ),
    // 検索・絞り込みの入力(NV-1・NV-2)。文字のキーは割り当てない(語に使う)。
    m(
        Mode::Search,
        "Enter",
        Action::Commit,
        Msg::KeyCommit,
        IN_PROMPT,
        1,
    ),
    m(
        Mode::Search,
        "Esc",
        Action::Cancel,
        Msg::KeyCancel,
        IN_PROMPT,
        2,
    ),
    m(
        Mode::Search,
        "Backspace",
        Action::DeleteBack,
        Msg::KeyDeleteBack,
        IN_PROMPT,
        0,
    ),
    m(
        Mode::Filter,
        "Enter",
        Action::Commit,
        Msg::KeyCommit,
        IN_PROMPT,
        1,
    ),
    m(
        Mode::Filter,
        "Esc",
        Action::Cancel,
        Msg::KeyFilterClear,
        IN_PROMPT,
        2,
    ),
    m(
        Mode::Filter,
        "Backspace",
        Action::DeleteBack,
        Msg::KeyDeleteBack,
        IN_PROMPT,
        0,
    ),
    // 詳細の表示(NV-6・SR-16)
    m(
        Mode::Detail,
        "Enter",
        Action::Edit,
        Msg::KeyEdit,
        IN_DETAIL,
        1,
    ),
    m(
        Mode::Detail,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_DETAIL,
        2,
    ),
    m(
        Mode::Detail,
        "K",
        Action::Close,
        Msg::KeyClose,
        IN_DETAIL,
        2,
    ),
    // navigation.detail-url-open: 選んでいる項目の URL を開く(表の `O` と同じ。下の帯には出さない)。
    m(
        Mode::Detail,
        "O",
        Action::OpenUrl,
        Msg::KeyOpenUrl,
        IN_DETAIL,
        0,
    ),
    m(Mode::Detail, "j", Action::Down, Msg::KeyDown, IN_DETAIL, 3),
    m(
        Mode::Detail,
        "Down",
        Action::Down,
        Msg::KeyDown,
        IN_DETAIL,
        3,
    ),
    m(Mode::Detail, "k", Action::Up, Msg::KeyUp, IN_DETAIL, 4),
    m(Mode::Detail, "Up", Action::Up, Msg::KeyUp, IN_DETAIL, 4),
    // navigation.detail-next-note: 閉じずに次・前のノートへ(長い説明を続けて読む)。
    m(
        Mode::Detail,
        "l",
        Action::NextNote,
        Msg::KeyNextNote,
        IN_DETAIL,
        6,
    ),
    m(
        Mode::Detail,
        "Right",
        Action::NextNote,
        Msg::KeyNextNote,
        IN_DETAIL,
        6,
    ),
    m(
        Mode::Detail,
        "h",
        Action::PrevNote,
        Msg::KeyPrevNote,
        IN_DETAIL,
        7,
    ),
    m(
        Mode::Detail,
        "Left",
        Action::PrevNote,
        Msg::KeyPrevNote,
        IN_DETAIL,
        7,
    ),
    m(
        Mode::Detail,
        "PageDown",
        Action::PageDown,
        Msg::KeyPageDown,
        IN_DETAIL,
        0,
    ),
    m(
        Mode::Detail,
        "PageUp",
        Action::PageUp,
        Msg::KeyPageUp,
        IN_DETAIL,
        0,
    ),
    m(Mode::Detail, "g g", Action::Top, Msg::KeyTop, IN_DETAIL, 0),
    m(
        Mode::Detail,
        "G",
        Action::Bottom,
        Msg::KeyBottom,
        IN_DETAIL,
        0,
    ),
    m(Mode::Detail, "?", Action::Help, Msg::KeyHelp, IN_DETAIL, 5),
    // ビューの設定の中(NV-13・NV-18・NV-19・NV-21・NV-22)
    m(
        Mode::Settings,
        "Enter",
        Action::Run,
        Msg::KeyDecide,
        IN_SETTINGS,
        1,
    ),
    // screen.settings-apply-key: 「反映」のボタンまで動かなくても、どの区画からでも反映する(表の保存と同じキー)。
    m(
        Mode::Settings,
        "Ctrl+s",
        Action::ApplySettings,
        Msg::BtnApply,
        IN_SETTINGS,
        2,
    ),
    m(
        Mode::Settings,
        "Space",
        Action::Toggle,
        Msg::KeyToggle,
        IN_SETTINGS,
        2,
    ),
    m(
        Mode::Settings,
        "Esc",
        Action::Cancel,
        Msg::KeyBackCancel,
        IN_SETTINGS,
        3,
    ),
    m(
        Mode::Settings,
        "Tab",
        Action::NextSection,
        Msg::KeyNextSection,
        IN_SETTINGS,
        4,
    ),
    m(
        Mode::Settings,
        "Shift+Tab",
        Action::PrevSection,
        Msg::KeyPrevSection,
        IN_SETTINGS,
        0,
    ),
    // navigation.settings-sections-digits: 左の一覧の番号の区画へ。
    m(
        Mode::Settings,
        "1",
        Action::GoToSection(1),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "2",
        Action::GoToSection(2),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "3",
        Action::GoToSection(3),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "4",
        Action::GoToSection(4),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "5",
        Action::GoToSection(5),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "6",
        Action::GoToSection(6),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "7",
        Action::GoToSection(7),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "8",
        Action::GoToSection(8),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "9",
        Action::GoToSection(9),
        Msg::KeyGoToSection,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "j",
        Action::Down,
        Msg::KeyDown,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "Down",
        Action::Down,
        Msg::KeyDown,
        IN_SETTINGS,
        0,
    ),
    m(Mode::Settings, "k", Action::Up, Msg::KeyUp, IN_SETTINGS, 0),
    m(Mode::Settings, "Up", Action::Up, Msg::KeyUp, IN_SETTINGS, 0),
    m(
        Mode::Settings,
        "h",
        Action::Left,
        Msg::KeyLeft,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "Left",
        Action::Left,
        Msg::KeyLeft,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "l",
        Action::Right,
        Msg::KeyRight,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "Right",
        Action::Right,
        Msg::KeyRight,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::Settings,
        "K",
        Action::MoveItemUp,
        Msg::KeyMoveItemUp,
        IN_SETTINGS,
        5,
    ),
    m(
        Mode::Settings,
        "Shift+Up",
        Action::MoveItemUp,
        Msg::KeyMoveItemUp,
        IN_SETTINGS,
        5,
    ),
    m(
        Mode::Settings,
        "J",
        Action::MoveItemDown,
        Msg::KeyMoveItemDown,
        IN_SETTINGS,
        6,
    ),
    m(
        Mode::Settings,
        "Shift+Down",
        Action::MoveItemDown,
        Msg::KeyMoveItemDown,
        IN_SETTINGS,
        6,
    ),
    m(
        Mode::Settings,
        "d",
        Action::RemoveItem,
        Msg::KeyDelete,
        IN_SETTINGS,
        7,
    ),
    m(
        Mode::Settings,
        "Delete",
        Action::RemoveItem,
        Msg::KeyDelete,
        IN_SETTINGS,
        7,
    ),
    m(
        Mode::Settings,
        "Backspace",
        Action::RemoveItem,
        Msg::KeyDelete,
        IN_SETTINGS,
        7,
    ),
    m(
        Mode::Settings,
        "?",
        Action::Help,
        Msg::KeyHelp,
        IN_SETTINGS,
        0,
    ),
    m(
        Mode::SettingsText,
        "Enter",
        Action::Commit,
        Msg::KeyDecide,
        IN_SETTINGS,
        1,
    ),
    m(
        Mode::SettingsText,
        "Esc",
        Action::Cancel,
        Msg::KeyBack,
        IN_SETTINGS,
        2,
    ),
    m(
        Mode::SettingsText,
        "Backspace",
        Action::DeleteBack,
        Msg::KeyDeleteBack,
        IN_SETTINGS,
        0,
    ),
    // 設定の帯の中(NV-16・NV-22)
    m(
        Mode::Chips,
        "Backspace",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_CHIPS,
        1,
    ),
    m(
        Mode::Chips,
        "Delete",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_CHIPS,
        1,
    ),
    m(
        Mode::Chips,
        "h",
        Action::Left,
        Msg::KeyLeftItem,
        IN_CHIPS,
        2,
    ),
    m(
        Mode::Chips,
        "Left",
        Action::Left,
        Msg::KeyLeftItem,
        IN_CHIPS,
        2,
    ),
    m(
        Mode::Chips,
        "l",
        Action::Right,
        Msg::KeyRightItem,
        IN_CHIPS,
        3,
    ),
    m(
        Mode::Chips,
        "Right",
        Action::Right,
        Msg::KeyRightItem,
        IN_CHIPS,
        3,
    ),
    m(
        Mode::Chips,
        "Enter",
        Action::ViewSettings,
        Msg::KeyViewSettings,
        IN_CHIPS,
        4,
    ),
    m(
        Mode::Chips,
        "Esc",
        Action::Close,
        Msg::KeyBackToTable,
        IN_CHIPS,
        5,
    ),
    m(
        Mode::Chips,
        "f",
        Action::Close,
        Msg::KeyBackToTable,
        IN_CHIPS,
        5,
    ),
    m(Mode::Chips, "?", Action::Help, Msg::KeyHelp, IN_CHIPS, 0),
    // 通知の欄の中(notice.focus・notice.jump)
    m(
        Mode::Notice,
        "h",
        Action::Left,
        Msg::KeyLeftItem,
        IN_NOTICE,
        2,
    ),
    m(
        Mode::Notice,
        "Left",
        Action::Left,
        Msg::KeyLeftItem,
        IN_NOTICE,
        2,
    ),
    m(
        Mode::Notice,
        "l",
        Action::Right,
        Msg::KeyRightItem,
        IN_NOTICE,
        3,
    ),
    m(
        Mode::Notice,
        "Right",
        Action::Right,
        Msg::KeyRightItem,
        IN_NOTICE,
        3,
    ),
    m(
        Mode::Notice,
        "k",
        Action::Up,
        Msg::KeyLeftItem,
        IN_NOTICE,
        0,
    ),
    m(
        Mode::Notice,
        "Up",
        Action::Up,
        Msg::KeyLeftItem,
        IN_NOTICE,
        0,
    ),
    m(
        Mode::Notice,
        "j",
        Action::Down,
        Msg::KeyRightItem,
        IN_NOTICE,
        0,
    ),
    m(
        Mode::Notice,
        "Down",
        Action::Down,
        Msg::KeyRightItem,
        IN_NOTICE,
        0,
    ),
    m(
        Mode::Notice,
        "Enter",
        Action::Run,
        Msg::KeyNoticeOpen,
        IN_NOTICE,
        1,
    ),
    m(
        Mode::Notice,
        "Esc",
        Action::Close,
        Msg::KeyBackToTable,
        IN_NOTICE,
        4,
    ),
    m(
        Mode::Notice,
        "m",
        Action::Close,
        Msg::KeyBackToTable,
        IN_NOTICE,
        4,
    ),
    m(Mode::Notice, "?", Action::Help, Msg::KeyHelp, IN_NOTICE, 0),
    // リストの選択の中(CE-16・CE-17・CE-19・CE-11)。文字1つのキーは割り当てない(打つ文字は検索に入る)。
    // screen.checklist-keys: 検索が空のとき Enter・Space=付け外し(窓は開いたまま)。検索中は Space=空白・Enter=選んだ
    // 候補を付けるだけ(既に付いていれば何もしない。新規なら足す)で検索を空に戻す。窓の一番下の「[ 決める ]」の行の
    // Enter と、どの行でも Tab で決める。Esc でやめる。
    // CE-26: 新しいノートの窓では、どの欄からでも Ctrl+S で作る(入力とリストの選択の両方)。
    m(
        Mode::ListPick,
        "Ctrl+s",
        Action::CreateNote,
        Msg::KeyCreateNote,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Ctrl+s",
        Action::CreateNote,
        Msg::KeyCreateNote,
        INPUT,
        0,
    ),
    // CE-33: 作ってすぐエディタで開く。
    m(
        Mode::ListPick,
        "Ctrl+e",
        Action::CreateNoteEdit,
        Msg::KeyCreateNoteEdit,
        INPUT,
        0,
    ),
    m(
        Mode::Edit,
        "Ctrl+e",
        Action::CreateNoteEdit,
        Msg::KeyCreateNoteEdit,
        INPUT,
        0,
    ),
    m(
        Mode::ListPick,
        "Tab",
        Action::Commit,
        Msg::KeyDecide,
        IN_PICK,
        2,
    ),
    // cell-edit.new-note-form-move: 新しいノートの窓のリストの欄から、前の欄へ(セルの窓では何もしない)。
    m(
        Mode::ListPick,
        "Shift+Tab",
        Action::CommitPrev,
        Msg::KeyCommitPrev,
        IN_PICK,
        6,
    ),
    m(
        Mode::ListPick,
        "Enter",
        Action::Run,
        Msg::KeyPickRun,
        IN_PICK,
        1,
    ),
    m(
        Mode::ListPick,
        "Space",
        Action::Toggle,
        Msg::KeyPickToggle,
        IN_PICK,
        4,
    ),
    m(
        Mode::ListPick,
        "Esc",
        Action::Cancel,
        Msg::KeyStop,
        IN_PICK,
        3,
    ),
    m(
        Mode::ListPick,
        "Ctrl+r",
        Action::Revert,
        Msg::KeyPickRevert,
        IN_PICK,
        5,
    ),
    m(
        Mode::ListPick,
        "Up",
        Action::ListUp,
        Msg::KeyPrevItem,
        IN_PICK,
        0,
    ),
    m(
        Mode::ListPick,
        "Down",
        Action::ListDown,
        Msg::KeyNextItem,
        IN_PICK,
        0,
    ),
    m(
        Mode::ListPick,
        "Ctrl+p",
        Action::ListUp,
        Msg::KeyPrevItem,
        IN_PICK,
        0,
    ),
    m(
        Mode::ListPick,
        "Ctrl+n",
        Action::ListDown,
        Msg::KeyNextItem,
        IN_PICK,
        0,
    ),
    m(
        Mode::ListPick,
        "PageUp",
        Action::PageUp,
        Msg::KeyPageUp,
        IN_PICK,
        0,
    ),
    m(
        Mode::ListPick,
        "PageDown",
        Action::PageDown,
        Msg::KeyPageDown,
        IN_PICK,
        0,
    ),
    m(
        Mode::ListPick,
        "Backspace",
        Action::DeleteBack,
        Msg::KeyDeleteBack,
        IN_PICK,
        0,
    ),
    // 保存の確認(WB-9・WB-16)
    m(
        Mode::Confirm,
        "Enter",
        Action::SaveAll,
        Msg::KeySaveAll,
        REVIEW,
        1,
    ),
    m(Mode::Confirm, "Esc", Action::Back, Msg::KeyBack, REVIEW, 2),
    m(Mode::Confirm, "q", Action::Back, Msg::KeyBack, REVIEW, 2),
    m(
        Mode::Confirm,
        "j",
        Action::NextFile,
        Msg::KeyNextFile,
        REVIEW,
        5,
    ),
    m(
        Mode::Confirm,
        "Down",
        Action::NextFile,
        Msg::KeyNextFile,
        REVIEW,
        5,
    ),
    m(
        Mode::Confirm,
        "k",
        Action::PrevFile,
        Msg::KeyPrevFile,
        REVIEW,
        6,
    ),
    m(
        Mode::Confirm,
        "Up",
        Action::PrevFile,
        Msg::KeyPrevFile,
        REVIEW,
        6,
    ),
    m(
        Mode::Confirm,
        "o",
        Action::Overwrite,
        Msg::KeyOverwrite,
        REVIEW,
        3,
    ),
    m(
        Mode::Confirm,
        "d",
        Action::DiscardRow,
        Msg::KeyDiscardRow,
        REVIEW,
        4,
    ),
    m(Mode::Confirm, "?", Action::Help, Msg::KeyHelp, REVIEW, 0),
    // 終了の確認(WB-11)
    m(Mode::Quit, "s", Action::QuitSave, Msg::KeyQuitSave, QUIT, 1),
    m(
        Mode::Quit,
        "d",
        Action::QuitDiscard,
        Msg::KeyQuitDiscard,
        QUIT,
        2,
    ),
    m(Mode::Quit, "Esc", Action::Back, Msg::KeyBack, QUIT, 3),
    m(Mode::Quit, "?", Action::Help, Msg::KeyHelp, QUIT, 0),
    // ヘルプの中(SR-5)。↑↓ で項目を選び、Enter で「今押せるキー」の項目をする(screen.help-run)。
    m(Mode::Help, "Enter", Action::Run, Msg::KeyRun, IN_HELP, 1),
    m(Mode::Help, "Esc", Action::Close, Msg::KeyClose, IN_HELP, 2),
    m(Mode::Help, "q", Action::Close, Msg::KeyClose, IN_HELP, 2),
    m(Mode::Help, "?", Action::Close, Msg::KeyClose, IN_HELP, 2),
    m(Mode::Help, "j", Action::Down, Msg::KeyNextItem, IN_HELP, 3),
    m(
        Mode::Help,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_HELP,
        3,
    ),
    m(Mode::Help, "k", Action::Up, Msg::KeyPrevItem, IN_HELP, 4),
    m(Mode::Help, "Up", Action::Up, Msg::KeyPrevItem, IN_HELP, 4),
    m(
        Mode::Help,
        "PageDown",
        Action::PageDown,
        Msg::KeyPageDown,
        IN_HELP,
        0,
    ),
    m(
        Mode::Help,
        "PageUp",
        Action::PageUp,
        Msg::KeyPageUp,
        IN_HELP,
        0,
    ),
    m(Mode::Help, "g g", Action::Top, Msg::KeyTop, IN_HELP, 0),
    m(Mode::Help, "G", Action::Bottom, Msg::KeyBottom, IN_HELP, 0),
    // パレットの中(SR-14)。文字のキーは割り当てない(探す文字に使う)。
    m(
        Mode::Palette,
        "Enter",
        Action::Run,
        Msg::KeyRun,
        IN_PALETTE,
        1,
    ),
    m(
        Mode::Palette,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_PALETTE,
        2,
    ),
    m(
        Mode::Palette,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_PALETTE,
        3,
    ),
    m(
        Mode::Palette,
        "Ctrl+n",
        Action::Down,
        Msg::KeyNextItem,
        IN_PALETTE,
        3,
    ),
    m(
        Mode::Palette,
        "Up",
        Action::Up,
        Msg::KeyPrevItem,
        IN_PALETTE,
        4,
    ),
    m(
        Mode::Palette,
        "Ctrl+p",
        Action::Up,
        Msg::KeyPrevItem,
        IN_PALETTE,
        4,
    ),
    m(
        Mode::Palette,
        "Backspace",
        Action::DeleteBack,
        Msg::KeyDeleteBack,
        IN_PALETTE,
        0,
    ),
    // その場の操作の一覧の中(SR-24)。ほかのキーは表のモードのキーとして読み、一覧の項目なら実行する(menu.rs)。
    m(Mode::Menu, "Enter", Action::Run, Msg::KeyRun, IN_MENU, 1),
    m(Mode::Menu, "Esc", Action::Close, Msg::KeyClose, IN_MENU, 2),
    m(Mode::Menu, "j", Action::Down, Msg::KeyNextItem, IN_MENU, 3),
    m(
        Mode::Menu,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_MENU,
        3,
    ),
    m(Mode::Menu, "k", Action::Up, Msg::KeyPrevItem, IN_MENU, 4),
    m(Mode::Menu, "Up", Action::Up, Msg::KeyPrevItem, IN_MENU, 4),
    m(Mode::Menu, "g g", Action::Top, Msg::KeyTop, IN_MENU, 0),
    m(Mode::Menu, "G", Action::Bottom, Msg::KeyBottom, IN_MENU, 0),
    // 並べ替えの窓の中(NV-24。sorts.rs)。Enter で向きを変えるか列を足し、d で外し、K・J で順を入れ替える。
    m(
        Mode::Sorts,
        "Enter",
        Action::Run,
        Msg::KeySortsRun,
        IN_SORTS,
        1,
    ),
    m(
        Mode::Sorts,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_SORTS,
        2,
    ),
    m(Mode::Sorts, "q", Action::Close, Msg::KeyClose, IN_SORTS, 0),
    m(
        Mode::Sorts,
        "j",
        Action::Down,
        Msg::KeyNextItem,
        IN_SORTS,
        0,
    ),
    m(
        Mode::Sorts,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_SORTS,
        0,
    ),
    m(Mode::Sorts, "k", Action::Up, Msg::KeyPrevItem, IN_SORTS, 0),
    m(Mode::Sorts, "Up", Action::Up, Msg::KeyPrevItem, IN_SORTS, 0),
    m(
        Mode::Sorts,
        "d",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_SORTS,
        3,
    ),
    m(
        Mode::Sorts,
        "Delete",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_SORTS,
        0,
    ),
    m(
        Mode::Sorts,
        "Backspace",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_SORTS,
        0,
    ),
    m(
        Mode::Sorts,
        "K",
        Action::MoveItemUp,
        Msg::KeyMoveItemUp,
        IN_SORTS,
        4,
    ),
    m(
        Mode::Sorts,
        "Shift+Up",
        Action::MoveItemUp,
        Msg::KeyMoveItemUp,
        IN_SORTS,
        0,
    ),
    m(
        Mode::Sorts,
        "J",
        Action::MoveItemDown,
        Msg::KeyMoveItemDown,
        IN_SORTS,
        5,
    ),
    m(
        Mode::Sorts,
        "Shift+Down",
        Action::MoveItemDown,
        Msg::KeyMoveItemDown,
        IN_SORTS,
        0,
    ),
    // 列の値の頻度表の中(NV-9。freq.rs)。Enter で選んだ値の行だけに絞り、Esc で何もせず閉じる。
    m(
        Mode::Freq,
        "Enter",
        Action::Run,
        Msg::KeyFreqRun,
        IN_FREQ,
        1,
    ),
    m(Mode::Freq, "Esc", Action::Close, Msg::KeyClose, IN_FREQ, 2),
    m(Mode::Freq, "j", Action::Down, Msg::KeyNextItem, IN_FREQ, 3),
    m(
        Mode::Freq,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_FREQ,
        3,
    ),
    m(Mode::Freq, "k", Action::Up, Msg::KeyPrevItem, IN_FREQ, 4),
    m(Mode::Freq, "Up", Action::Up, Msg::KeyPrevItem, IN_FREQ, 4),
    m(Mode::Freq, "g g", Action::Top, Msg::KeyTop, IN_FREQ, 0),
    m(Mode::Freq, "G", Action::Bottom, Msg::KeyBottom, IN_FREQ, 0),
    // 絞り込みの窓の中(NV-29。filters.rs)。Enter で条件を直すか足す段へ進み、Space で値のチェック、d で外す。←→ で条件の行の欄(列・比べ方・値)を選ぶ。
    // screen.checklist-keys: 値の一覧では Enter も値のチェック。一番下の「[ 決める ]」の行の Enter か Tab で決める。
    m(
        Mode::FilterWin,
        "h",
        Action::Left,
        Msg::KeyFiltersCell,
        IN_FILTERS,
        5,
    ),
    m(
        Mode::FilterWin,
        "Left",
        Action::Left,
        Msg::KeyFiltersCell,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "l",
        Action::Right,
        Msg::KeyFiltersCell,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "Right",
        Action::Right,
        Msg::KeyFiltersCell,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "Enter",
        Action::Run,
        Msg::KeyFiltersRun,
        IN_FILTERS,
        1,
    ),
    m(
        Mode::FilterWin,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_FILTERS,
        2,
    ),
    m(
        Mode::FilterWin,
        "q",
        Action::Close,
        Msg::KeyClose,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "j",
        Action::Down,
        Msg::KeyNextItem,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "k",
        Action::Up,
        Msg::KeyPrevItem,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "Up",
        Action::Up,
        Msg::KeyPrevItem,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "Space",
        Action::Toggle,
        Msg::KeyFiltersCheck,
        IN_FILTERS,
        3,
    ),
    m(
        Mode::FilterWin,
        "Tab",
        Action::Commit,
        Msg::KeyDecide,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "d",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_FILTERS,
        4,
    ),
    m(
        Mode::FilterWin,
        "Delete",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterWin,
        "Backspace",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::FilterText,
        "Enter",
        Action::Commit,
        Msg::KeyDecide,
        IN_FILTERS,
        1,
    ),
    m(
        Mode::FilterText,
        "Esc",
        Action::Cancel,
        Msg::KeyBack,
        IN_FILTERS,
        2,
    ),
    m(
        Mode::FilterText,
        "Backspace",
        Action::DeleteBack,
        Msg::KeyDeleteBack,
        IN_FILTERS,
        0,
    ),
    // 表の一覧の引き出しの中(WS-8。drawer.rs)。Enter で選んだ表(かページ)へ移る。
    m(
        Mode::Drawer,
        "Enter",
        Action::Run,
        Msg::KeyDrawerRun,
        IN_DRAWER,
        1,
    ),
    m(
        Mode::Drawer,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_DRAWER,
        2,
    ),
    m(
        Mode::Drawer,
        "q",
        Action::Close,
        Msg::KeyClose,
        IN_DRAWER,
        0,
    ),
    m(
        Mode::Drawer,
        "w",
        Action::Close,
        Msg::KeyClose,
        IN_DRAWER,
        0,
    ),
    m(
        Mode::Drawer,
        "j",
        Action::Down,
        Msg::KeyNextItem,
        IN_DRAWER,
        0,
    ),
    m(
        Mode::Drawer,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_DRAWER,
        0,
    ),
    m(
        Mode::Drawer,
        "k",
        Action::Up,
        Msg::KeyPrevItem,
        IN_DRAWER,
        0,
    ),
    m(
        Mode::Drawer,
        "Up",
        Action::Up,
        Msg::KeyPrevItem,
        IN_DRAWER,
        0,
    ),
    m(Mode::Drawer, "g g", Action::Top, Msg::KeyTop, IN_DRAWER, 0),
    m(
        Mode::Drawer,
        "G",
        Action::Bottom,
        Msg::KeyBottom,
        IN_DRAWER,
        0,
    ),
    // 画面の型のメニューの窓の中(REL-8。screen_menu.rs)。Enter で選んだ画面に切り替える。
    m(
        Mode::ScreenMenu,
        "Enter",
        Action::Run,
        Msg::KeyScreenMenuRun,
        IN_SCREEN_MENU,
        1,
    ),
    m(
        Mode::ScreenMenu,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_SCREEN_MENU,
        2,
    ),
    m(
        Mode::ScreenMenu,
        "q",
        Action::Close,
        Msg::KeyClose,
        IN_SCREEN_MENU,
        0,
    ),
    m(
        Mode::ScreenMenu,
        "j",
        Action::Down,
        Msg::KeyNextItem,
        IN_SCREEN_MENU,
        0,
    ),
    m(
        Mode::ScreenMenu,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_SCREEN_MENU,
        0,
    ),
    m(
        Mode::ScreenMenu,
        "k",
        Action::Up,
        Msg::KeyPrevItem,
        IN_SCREEN_MENU,
        0,
    ),
    m(
        Mode::ScreenMenu,
        "Up",
        Action::Up,
        Msg::KeyPrevItem,
        IN_SCREEN_MENU,
        0,
    ),
    // 列の型の窓の中(CE-35。type_menu.rs)。Enter で選んだ型にする。
    m(
        Mode::ColumnType,
        "Enter",
        Action::Run,
        Msg::KeyColumnTypeRun,
        IN_COLUMN_TYPE,
        1,
    ),
    m(
        Mode::ColumnType,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_COLUMN_TYPE,
        2,
    ),
    m(
        Mode::ColumnType,
        "q",
        Action::Close,
        Msg::KeyClose,
        IN_COLUMN_TYPE,
        0,
    ),
    m(
        Mode::ColumnType,
        "j",
        Action::Down,
        Msg::KeyNextItem,
        IN_COLUMN_TYPE,
        0,
    ),
    m(
        Mode::ColumnType,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_COLUMN_TYPE,
        0,
    ),
    m(
        Mode::ColumnType,
        "k",
        Action::Up,
        Msg::KeyPrevItem,
        IN_COLUMN_TYPE,
        0,
    ),
    m(
        Mode::ColumnType,
        "Up",
        Action::Up,
        Msg::KeyPrevItem,
        IN_COLUMN_TYPE,
        0,
    ),
    // REL-7: 関係マップ。↑↓ で表、←→ でその表のつながり、Enter で表を開く。
    m(
        Mode::Relations,
        "Enter",
        Action::Run,
        Msg::KeyRelOpen,
        IN_RELMAP,
        1,
    ),
    m(
        Mode::Relations,
        "Esc",
        Action::Close,
        Msg::KeyRelBack,
        IN_RELMAP,
        2,
    ),
    m(
        Mode::Relations,
        "R",
        Action::RelationMap,
        Msg::KeyRelBack,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "q",
        Action::Close,
        Msg::KeyRelBack,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "j",
        Action::Down,
        Msg::KeyRelNextTable,
        IN_RELMAP,
        3,
    ),
    m(
        Mode::Relations,
        "Down",
        Action::Down,
        Msg::KeyRelNextTable,
        IN_RELMAP,
        3,
    ),
    m(
        Mode::Relations,
        "k",
        Action::Up,
        Msg::KeyRelPrevTable,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "Up",
        Action::Up,
        Msg::KeyRelPrevTable,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "l",
        Action::Right,
        Msg::KeyRelNextLink,
        IN_RELMAP,
        4,
    ),
    m(
        Mode::Relations,
        "Right",
        Action::Right,
        Msg::KeyRelNextLink,
        IN_RELMAP,
        4,
    ),
    m(
        Mode::Relations,
        "h",
        Action::Left,
        Msg::KeyRelPrevLink,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "Left",
        Action::Left,
        Msg::KeyRelPrevLink,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "a",
        Action::NewNote,
        Msg::KeyNewNote,
        IN_RELMAP,
        5,
    ),
    // keyboard.mouse-has-key: ヘッダーの設定・パンくずの表の名前・「+ 新規」と同じ操作(表の画面と同じキー)。
    m(
        Mode::Relations,
        "o",
        Action::ViewSettings,
        Msg::KeyViewSettings,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "w",
        Action::WsDrawer,
        Msg::KeyWsDrawer,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "Tab",
        Action::NextSection,
        Msg::KeyRelLinkedFocus,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "V",
        Action::ScreenMenu,
        Msg::KeyScreenMenu,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Relations,
        "?",
        Action::Help,
        Msg::KeyHelp,
        IN_RELMAP,
        0,
    ), // TR-1・TR-3〜TR-7: 木の画面。↑↓ で選び、←→ で開閉と欄の移り、Tab で欄を切り替え、Enter で開閉か表へ。
    m(
        Mode::Tree,
        "Enter",
        Action::Run,
        Msg::KeyTreeRun,
        IN_TREE,
        1,
    ),
    m(
        Mode::Tree,
        "Esc",
        Action::Close,
        Msg::KeyRelBack,
        IN_TREE,
        2,
    ),
    m(
        Mode::Tree,
        "T",
        Action::TreeView,
        Msg::KeyRelBack,
        IN_TREE,
        0,
    ),
    m(Mode::Tree, "q", Action::Close, Msg::KeyRelBack, IN_TREE, 0),
    m(Mode::Tree, "j", Action::Down, Msg::KeyTreeNext, IN_TREE, 0),
    m(
        Mode::Tree,
        "Down",
        Action::Down,
        Msg::KeyTreeNext,
        IN_TREE,
        0,
    ),
    m(Mode::Tree, "k", Action::Up, Msg::KeyTreePrev, IN_TREE, 0),
    m(Mode::Tree, "Up", Action::Up, Msg::KeyTreePrev, IN_TREE, 0),
    m(Mode::Tree, "l", Action::Right, Msg::KeyTreeIn, IN_TREE, 0),
    m(
        Mode::Tree,
        "Right",
        Action::Right,
        Msg::KeyTreeIn,
        IN_TREE,
        0,
    ),
    m(Mode::Tree, "h", Action::Left, Msg::KeyTreeOut, IN_TREE, 0),
    m(
        Mode::Tree,
        "Left",
        Action::Left,
        Msg::KeyTreeOut,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "Space",
        Action::Toggle,
        Msg::KeyTreeToggle,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "Tab",
        Action::NextSection,
        Msg::KeyTreePane,
        IN_TREE,
        3,
    ),
    m(
        Mode::Tree,
        "Shift+Tab",
        Action::PrevSection,
        Msg::KeyTreePane,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "o",
        Action::OpenUrl,
        Msg::KeyOpenUrl,
        IN_TREE,
        4,
    ),
    m(Mode::Tree, "x", Action::Menu, Msg::KeyTreeMenu, IN_TREE, 5),
    // tree.move-row-pick・tree.reorder-move: 行を別のフォルダへ移す・上下に動かす(ためた変更は u で取り消し、Ctrl+s で保存)。
    m(
        Mode::Tree,
        "m",
        Action::TreeMoveRow,
        Msg::KeyTreeMoveRow,
        IN_TREE,
        6,
    ),
    m(
        Mode::Tree,
        "K",
        Action::MoveItemUp,
        Msg::KeyMoveItemUp,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "Shift+Up",
        Action::MoveItemUp,
        Msg::KeyMoveItemUp,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "J",
        Action::MoveItemDown,
        Msg::KeyMoveItemDown,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "Shift+Down",
        Action::MoveItemDown,
        Msg::KeyMoveItemDown,
        IN_TREE,
        0,
    ),
    m(Mode::Tree, "u", Action::Undo, Msg::KeyUndo, IN_TREE, 0),
    m(Mode::Tree, "Ctrl+z", Action::Undo, Msg::KeyUndo, IN_TREE, 0),
    m(Mode::Tree, "U", Action::Redo, Msg::KeyRedo, IN_TREE, 0),
    m(Mode::Tree, "Ctrl+r", Action::Redo, Msg::KeyRedo, IN_TREE, 0),
    m(Mode::Tree, "Ctrl+s", Action::Save, Msg::KeySave, IN_TREE, 7),
    m(
        Mode::Tree,
        ":",
        Action::Palette,
        Msg::KeyCommands,
        IN_TREE,
        0,
    ),
    // keyboard.mouse-has-key: ヘッダーの設定・パンくずの表の名前・「+ 新規」と同じ操作(表の画面と同じキー)。
    m(
        Mode::Tree,
        "O",
        Action::ViewSettings,
        Msg::KeyViewSettings,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "w",
        Action::WsDrawer,
        Msg::KeyWsDrawer,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "a",
        Action::NewNote,
        Msg::KeyNewNote,
        IN_TREE,
        0,
    ),
    m(
        Mode::Tree,
        "V",
        Action::ScreenMenu,
        Msg::KeyScreenMenu,
        IN_TREE,
        0,
    ),
    m(Mode::Tree, "?", Action::Help, Msg::KeyHelp, IN_TREE, 0),
    // GA-2〜GA-5: ガントの画面。↑↓ で行、←→ で時間軸、+- で単位、t で今日、Z で畳む・開く、Enter で表のその行へ。
    m(
        Mode::Gantt,
        "Enter",
        Action::Run,
        Msg::KeyGanttRun,
        IN_GANTT,
        1,
    ),
    m(
        Mode::Gantt,
        "Esc",
        Action::Close,
        Msg::KeyRelBack,
        IN_GANTT,
        2,
    ),
    m(
        Mode::Gantt,
        "C",
        Action::GanttView,
        Msg::KeyRelBack,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "q",
        Action::Close,
        Msg::KeyRelBack,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "j",
        Action::Down,
        Msg::KeyGanttNext,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "Down",
        Action::Down,
        Msg::KeyGanttNext,
        IN_GANTT,
        0,
    ),
    m(Mode::Gantt, "k", Action::Up, Msg::KeyGanttPrev, IN_GANTT, 0),
    m(
        Mode::Gantt,
        "Up",
        Action::Up,
        Msg::KeyGanttPrev,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "l",
        Action::Right,
        Msg::KeyGanttLater,
        IN_GANTT,
        3,
    ),
    m(
        Mode::Gantt,
        "Right",
        Action::Right,
        Msg::KeyGanttLater,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "h",
        Action::Left,
        Msg::KeyGanttEarlier,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "Left",
        Action::Left,
        Msg::KeyGanttEarlier,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "+",
        Action::ZoomIn,
        Msg::KeyGanttZoomIn,
        IN_GANTT,
        4,
    ),
    m(
        Mode::Gantt,
        "-",
        Action::ZoomOut,
        Msg::KeyGanttZoomOut,
        IN_GANTT,
        5,
    ),
    m(
        Mode::Gantt,
        "t",
        Action::Today,
        Msg::KeyGanttToday,
        IN_GANTT,
        6,
    ),
    m(
        Mode::Gantt,
        "Z",
        Action::ToggleTree,
        Msg::KeyToggleTree,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "Space",
        Action::ToggleTree,
        Msg::KeyToggleTree,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        ":",
        Action::Palette,
        Msg::KeyCommands,
        IN_GANTT,
        0,
    ),
    // keyboard.mouse-has-key: ヘッダーの設定・パンくずの表の名前・「+ 新規」と同じ操作(表の画面と同じキー)。
    m(
        Mode::Gantt,
        "o",
        Action::ViewSettings,
        Msg::KeyViewSettings,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "w",
        Action::WsDrawer,
        Msg::KeyWsDrawer,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "a",
        Action::NewNote,
        Msg::KeyNewNote,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "V",
        Action::ScreenMenu,
        Msg::KeyScreenMenu,
        IN_GANTT,
        0,
    ),
    m(Mode::Gantt, "?", Action::Help, Msg::KeyHelp, IN_GANTT, 0),
    // gantt.range-key・gantt.edit-move・gantt.edit-resize・gantt.edit-undo: 期間と、棒を動かす・伸ばす・縮める。
    m(
        Mode::Gantt,
        "r",
        Action::GanttRange,
        Msg::KeyGanttRange,
        IN_GANTT,
        7,
    ),
    m(
        Mode::Gantt,
        "L",
        Action::BarLater,
        Msg::KeyBarLater,
        IN_GANTT,
        8,
    ),
    m(
        Mode::Gantt,
        "H",
        Action::BarEarlier,
        Msg::KeyBarEarlier,
        IN_GANTT,
        9,
    ),
    m(
        Mode::Gantt,
        ">",
        Action::BarLonger,
        Msg::KeyBarLonger,
        IN_GANTT,
        10,
    ),
    m(
        Mode::Gantt,
        "<",
        Action::BarShorter,
        Msg::KeyBarShorter,
        IN_GANTT,
        11,
    ),
    m(Mode::Gantt, "u", Action::Undo, Msg::KeyUndo, IN_GANTT, 0),
    m(
        Mode::Gantt,
        "Ctrl+z",
        Action::Undo,
        Msg::KeyUndo,
        IN_GANTT,
        0,
    ),
    m(Mode::Gantt, "U", Action::Redo, Msg::KeyRedo, IN_GANTT, 0),
    m(
        Mode::Gantt,
        "Ctrl+r",
        Action::Redo,
        Msg::KeyRedo,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Gantt,
        "Ctrl+s",
        Action::Save,
        Msg::KeySave,
        IN_GANTT,
        0,
    ),
    // KB-2〜KB-5: カンバンの画面。↑↓ で札、←→ でレーン、H L で札を動かす(状態の値を書き換える)、u で取り消し、
    // Ctrl+s で表の保存の確かめ、Enter で表のその行へ。
    m(
        Mode::Kanban,
        "Enter",
        Action::Run,
        Msg::KeyKanbanRun,
        IN_KANBAN,
        1,
    ),
    m(
        Mode::Kanban,
        "Esc",
        Action::Close,
        Msg::KeyRelBack,
        IN_KANBAN,
        2,
    ),
    m(
        Mode::Kanban,
        "B",
        Action::KanbanView,
        Msg::KeyRelBack,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "q",
        Action::Close,
        Msg::KeyRelBack,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "j",
        Action::Down,
        Msg::KeyKanbanNext,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "Down",
        Action::Down,
        Msg::KeyKanbanNext,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "k",
        Action::Up,
        Msg::KeyKanbanPrev,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "Up",
        Action::Up,
        Msg::KeyKanbanPrev,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "l",
        Action::Right,
        Msg::KeyKanbanRight,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "Right",
        Action::Right,
        Msg::KeyKanbanRight,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "h",
        Action::Left,
        Msg::KeyKanbanLeft,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "Left",
        Action::Left,
        Msg::KeyKanbanLeft,
        IN_KANBAN,
        0,
    ),
    // keyboard.essential-keys-shown: 下の帯には大事な操作として `H/L 札を動かす` の1つにまとめて出す(順位なし)。
    m(
        Mode::Kanban,
        "L",
        Action::MoveCardRight,
        Msg::KeyMoveCardRight,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "H",
        Action::MoveCardLeft,
        Msg::KeyMoveCardLeft,
        IN_KANBAN,
        0,
    ),
    // kanban.move-stay: 札を動かしても、選ぶ所は元のレーンに残る(tbd~kanban.move-stay-keys)。
    m(
        Mode::Kanban,
        ">",
        Action::MoveCardRightStay,
        Msg::KeyMoveCardRightStay,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "<",
        Action::MoveCardLeftStay,
        Msg::KeyMoveCardLeftStay,
        IN_KANBAN,
        0,
    ),
    m(Mode::Kanban, "u", Action::Undo, Msg::KeyUndo, IN_KANBAN, 5),
    m(
        Mode::Kanban,
        "Ctrl+z",
        Action::Undo,
        Msg::KeyUndo,
        IN_KANBAN,
        0,
    ),
    m(Mode::Kanban, "U", Action::Redo, Msg::KeyRedo, IN_KANBAN, 0),
    m(
        Mode::Kanban,
        "Ctrl+r",
        Action::Redo,
        Msg::KeyRedo,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "Ctrl+s",
        Action::Save,
        Msg::KeySave,
        IN_KANBAN,
        6,
    ),
    m(
        Mode::Kanban,
        ":",
        Action::Palette,
        Msg::KeyCommands,
        IN_KANBAN,
        0,
    ),
    // keyboard.mouse-has-key: ヘッダーの設定・パンくずの表の名前・「+ 新規」と同じ操作(表の画面と同じキー)。
    m(
        Mode::Kanban,
        "o",
        Action::ViewSettings,
        Msg::KeyViewSettings,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "w",
        Action::WsDrawer,
        Msg::KeyWsDrawer,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "a",
        Action::NewNote,
        Msg::KeyNewNote,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Kanban,
        "V",
        Action::ScreenMenu,
        Msg::KeyScreenMenu,
        IN_KANBAN,
        0,
    ),
    m(Mode::Kanban, "?", Action::Help, Msg::KeyHelp, IN_KANBAN, 0),
    // CH-2〜CH-8: グラフの画面。↑↓ ←→ で選び、Tab で種類、x y a b で列と値、+ - で日付の単位、[ ] で印のグラフ、
    // c で累積、% で割合、Enter でその値の行だけに絞って表へ。
    m(
        Mode::Chart,
        "Enter",
        Action::Run,
        Msg::KeyChartRun,
        IN_CHART,
        1,
    ),
    m(
        Mode::Chart,
        "Esc",
        Action::Close,
        Msg::KeyRelBack,
        IN_CHART,
        2,
    ),
    m(
        Mode::Chart,
        "P",
        Action::ChartView,
        Msg::KeyRelBack,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "q",
        Action::Close,
        Msg::KeyRelBack,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "j",
        Action::Down,
        Msg::KeyChartNext,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "Down",
        Action::Down,
        Msg::KeyChartNext,
        IN_CHART,
        0,
    ),
    m(Mode::Chart, "k", Action::Up, Msg::KeyChartPrev, IN_CHART, 0),
    m(
        Mode::Chart,
        "Up",
        Action::Up,
        Msg::KeyChartPrev,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "l",
        Action::Right,
        Msg::KeyChartRight,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "Right",
        Action::Right,
        Msg::KeyChartRight,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "h",
        Action::Left,
        Msg::KeyChartLeft,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "Left",
        Action::Left,
        Msg::KeyChartLeft,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "Tab",
        Action::ChartKindNext,
        Msg::KeyChartKindNext,
        IN_CHART,
        3,
    ),
    m(
        Mode::Chart,
        "Shift+Tab",
        Action::ChartKindPrev,
        Msg::KeyChartKindPrev,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "x",
        Action::ChartX,
        Msg::KeyChartX,
        IN_CHART,
        4,
    ),
    m(
        Mode::Chart,
        "y",
        Action::ChartY,
        Msg::KeyChartY,
        IN_CHART,
        5,
    ),
    m(
        Mode::Chart,
        "a",
        Action::ChartAgg,
        Msg::KeyChartAgg,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "b",
        Action::ChartBy,
        Msg::KeyChartBy,
        IN_CHART,
        6,
    ),
    m(
        Mode::Chart,
        "+",
        Action::ChartFiner,
        Msg::KeyChartZoomIn,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "-",
        Action::ChartCoarser,
        Msg::KeyChartZoomOut,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "[",
        Action::ChartPrevSaved,
        Msg::KeyChartPrevSaved,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "]",
        Action::ChartNextSaved,
        Msg::KeyChartNextSaved,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "c",
        Action::ChartCumulative,
        Msg::KeyChartCumulative,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "%",
        Action::ChartPercent,
        Msg::KeyChartPercent,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        ":",
        Action::Palette,
        Msg::KeyCommands,
        IN_CHART,
        0,
    ),
    // keyboard.mouse-has-key: ヘッダーの設定・パンくずの表の名前・「+ 新規」と同じ操作(表の画面と同じキー)。
    m(
        Mode::Chart,
        "o",
        Action::ViewSettings,
        Msg::KeyViewSettings,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "w",
        Action::WsDrawer,
        Msg::KeyWsDrawer,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "A",
        Action::NewNote,
        Msg::KeyNewNote,
        IN_CHART,
        0,
    ),
    m(
        Mode::Chart,
        "V",
        Action::ScreenMenu,
        Msg::KeyScreenMenu,
        IN_CHART,
        0,
    ),
    m(Mode::Chart, "?", Action::Help, Msg::KeyHelp, IN_CHART, 0),
    // workspace.switch-open: お気に入りのワークスペースの切り替えの一覧(表・関係マップ・木・ガント・カンバン・グラフの
    // どの画面からでも。パレットの「ワークスペースを切り替える」からも)。
    b("W", Action::WsSwitch, Msg::CmdWsSwitch, FILE, 0),
    // keyboard.reach-every-mode・keyboard.mouse-has-key: ヘッダーの画面の型のメニューをキーでも開く(どの画面の型からも)。
    b("V", Action::ScreenMenu, Msg::KeyScreenMenu, FIND, 0),
    // keyboard.mouse-has-key: 下の帯の知らせ(問題の数・ルーチンの回・AI の案)と列の見出しの型の印のクリックと同じ操作。
    b("E", Action::ProblemsOnly, Msg::CmdProblemsOnly, SEARCH, 0),
    b("r", Action::RoutineRuns, Msg::CmdRoutineRuns, NOTE, 0),
    b("I", Action::AiProposals, Msg::CmdAiProposals, NOTE, 0),
    b("t", Action::ColumnType, Msg::CmdColumnType, SHAPE, 0),
    m(
        Mode::Relations,
        "W",
        Action::WsSwitch,
        Msg::CmdWsSwitch,
        IN_RELMAP,
        0,
    ),
    m(
        Mode::Tree,
        "W",
        Action::WsSwitch,
        Msg::CmdWsSwitch,
        IN_TREE,
        0,
    ),
    m(
        Mode::Gantt,
        "W",
        Action::WsSwitch,
        Msg::CmdWsSwitch,
        IN_GANTT,
        0,
    ),
    m(
        Mode::Kanban,
        "W",
        Action::WsSwitch,
        Msg::CmdWsSwitch,
        IN_KANBAN,
        0,
    ),
    m(
        Mode::Chart,
        "W",
        Action::WsSwitch,
        Msg::CmdWsSwitch,
        IN_CHART,
        0,
    ),
    // 関係マップからもパレット(ほかの画面の型と同じ。パレットの「ワークスペースを切り替える」を開けるように)。
    m(
        Mode::Relations,
        ":",
        Action::Palette,
        Msg::KeyCommands,
        IN_RELMAP,
        0,
    ),
    // 切り替えの一覧の中(workspace.switch-keys。switch.rs)。数字でその番号のワークスペースへ、Enter で選んだ所へ。
    // workspace.favorite-mark・workspace.favorite-reorder: a で今いる所を入れ、d で選んだお気に入りを外し、K・J で
    // 1つ上・下へ動かす(並べ替えの窓の d・K・J と同じ流儀)。
    m(
        Mode::Switch,
        "Enter",
        Action::Run,
        Msg::KeySwitchRun,
        IN_SWITCH,
        1,
    ),
    m(
        Mode::Switch,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_SWITCH,
        4,
    ),
    m(
        Mode::Switch,
        "q",
        Action::Close,
        Msg::KeyClose,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "j",
        Action::Down,
        Msg::KeyNextItem,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "Down",
        Action::Down,
        Msg::KeyNextItem,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "k",
        Action::Up,
        Msg::KeyPrevItem,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "Up",
        Action::Up,
        Msg::KeyPrevItem,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "a",
        Action::WsFavorite,
        Msg::KeySwitchAddHere,
        IN_SWITCH,
        2,
    ),
    m(
        Mode::Switch,
        "d",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_SWITCH,
        3,
    ),
    m(
        Mode::Switch,
        "Delete",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "Backspace",
        Action::RemoveItem,
        Msg::KeyRemove,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "K",
        Action::MoveItemUp,
        Msg::KeyMoveItemUp,
        IN_SWITCH,
        5,
    ),
    m(
        Mode::Switch,
        "Shift+Up",
        Action::MoveItemUp,
        Msg::KeyMoveItemUp,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "J",
        Action::MoveItemDown,
        Msg::KeyMoveItemDown,
        IN_SWITCH,
        6,
    ),
    m(
        Mode::Switch,
        "Shift+Down",
        Action::MoveItemDown,
        Msg::KeyMoveItemDown,
        IN_SWITCH,
        0,
    ),
    // workspace.switch-origin-key: 「0 最初に開いた所」へ戻る。
    m(
        Mode::Switch,
        "0",
        Action::Choose(0),
        Msg::KeySwitchOrigin,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "1",
        Action::Choose(1),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "2",
        Action::Choose(2),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "3",
        Action::Choose(3),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "4",
        Action::Choose(4),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "5",
        Action::Choose(5),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "6",
        Action::Choose(6),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "7",
        Action::Choose(7),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "8",
        Action::Choose(8),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    m(
        Mode::Switch,
        "9",
        Action::Choose(9),
        Msg::KeySwitchNumber,
        IN_SWITCH,
        0,
    ),
    // keyboard.mouse-has-key: 引き出しと切り替えの一覧のあいだは、パンくずのクリックと同じくキーでも行き来する。
    m(
        Mode::Drawer,
        "W",
        Action::WsSwitch,
        Msg::CmdWsSwitch,
        IN_DRAWER,
        0,
    ),
    m(
        Mode::Switch,
        "w",
        Action::WsDrawer,
        Msg::KeyWsDrawer,
        IN_SWITCH,
        0,
    ),
    // keyboard.help-key-shown: 文字を打たない窓のどれからも `?` でヘルプを開く(閉じると窓に戻る)。
    m(Mode::Menu, "?", Action::Help, Msg::KeyHelp, IN_MENU, 0),
    m(Mode::Freq, "?", Action::Help, Msg::KeyHelp, IN_FREQ, 0),
    m(Mode::Sorts, "?", Action::Help, Msg::KeyHelp, IN_SORTS, 0),
    m(Mode::Drawer, "?", Action::Help, Msg::KeyHelp, IN_DRAWER, 0),
    m(
        Mode::FilterWin,
        "?",
        Action::Help,
        Msg::KeyHelp,
        IN_FILTERS,
        0,
    ),
    m(
        Mode::ScreenMenu,
        "?",
        Action::Help,
        Msg::KeyHelp,
        IN_SCREEN_MENU,
        0,
    ),
    m(
        Mode::ColumnType,
        "?",
        Action::Help,
        Msg::KeyHelp,
        IN_COLUMN_TYPE,
        0,
    ),
    m(Mode::Switch, "?", Action::Help, Msg::KeyHelp, IN_SWITCH, 0),
    // keyboard.changes-notice: 既定のキーの変更の知らせと一覧。Esc・Enter・q で閉じ、j k で動かす。
    m(
        Mode::KeyChanges,
        "Enter",
        Action::Close,
        Msg::KeyClose,
        IN_KEY_CHANGES,
        1,
    ),
    m(
        Mode::KeyChanges,
        "Esc",
        Action::Close,
        Msg::KeyClose,
        IN_KEY_CHANGES,
        1,
    ),
    m(
        Mode::KeyChanges,
        "q",
        Action::Close,
        Msg::KeyClose,
        IN_KEY_CHANGES,
        0,
    ),
    m(
        Mode::KeyChanges,
        "j",
        Action::Down,
        Msg::KeyDown,
        IN_KEY_CHANGES,
        2,
    ),
    m(
        Mode::KeyChanges,
        "Down",
        Action::Down,
        Msg::KeyDown,
        IN_KEY_CHANGES,
        2,
    ),
    m(
        Mode::KeyChanges,
        "k",
        Action::Up,
        Msg::KeyUp,
        IN_KEY_CHANGES,
        3,
    ),
    m(
        Mode::KeyChanges,
        "Up",
        Action::Up,
        Msg::KeyUp,
        IN_KEY_CHANGES,
        3,
    ),
    m(
        Mode::KeyChanges,
        "?",
        Action::Help,
        Msg::KeyHelp,
        IN_KEY_CHANGES,
        4,
    ),
];

const fn n(key: &'static str, action: Action, msg: Msg, rank: u8) -> Binding {
    m(Mode::InputNormal, key, action, msg, IN_INPUT_NORMAL, rank)
}

/// vim モード(screen.vim-*。vim.rs)で足すキー。設定の `[keys]` の `vim = true` のときだけ、`BINDINGS` の写しに
/// 足す(`App::configure`。割り当て直しより先)。表の画面の `dd`・`p`・`.` と、入力の欄のノーマルのモード
/// (`input_normal`)のキー。数字は回数にしない(screen.vim-no-count。数字だけのキーは名前の条件の切り替え)。
pub const VIM_BINDINGS: &[Binding] = &[
    // screen.vim-dd: パレットの「ノートを消す」と同じ動作(範囲を選んでいるときは前置きの `d` だけで。vim.rs)。
    b("d d", Action::DeleteNote, Msg::CmdDeleteNote, EDIT, 0),
    b("p", Action::Paste, Msg::KeyPaste, EDIT, 0),
    b(".", Action::Repeat, Msg::KeyRepeat, EDIT, 0),
    // screen.vim-normal-keys: 動き。
    n("h", Action::CursorLeft, Msg::KeyLeft, 0),
    n("l", Action::CursorRight, Msg::KeyRight, 0),
    n("0", Action::CursorHome, Msg::KeyCursorHome, 0),
    n("$", Action::CursorEnd, Msg::KeyCursorEnd, 0),
    n("w", Action::WordNext, Msg::KeyWordNext, 0),
    n("b", Action::WordPrev, Msg::KeyWordPrev, 0),
    n("e", Action::WordEnd, Msg::KeyWordEnd, 0),
    // 挿入への移り。
    n("i", Action::Insert, Msg::KeyInsert, 1),
    n("a", Action::Append, Msg::KeyAppend, 2),
    n("I", Action::InsertStart, Msg::KeyInsertStart, 0),
    n("A", Action::AppendEnd, Msg::KeyAppendEnd, 0),
    // 消す。
    n("x", Action::DeleteForward, Msg::KeyDeleteUnder, 3),
    n("X", Action::DeleteBack, Msg::KeyDeleteBack, 0),
    n("d w", Action::DeleteWord, Msg::KeyDeleteWord, 0),
    n("d b", Action::DeleteWordBack, Msg::KeyDeleteWordBack, 0),
    n("d $", Action::DeleteToEnd, Msg::KeyDeleteToEnd, 0),
    n("D", Action::DeleteToEnd, Msg::KeyDeleteToEnd, 0),
    n("d d", Action::ClearInput, Msg::KeyClearInput, 0),
    // 替える。
    n("c w", Action::ChangeWord, Msg::KeyChangeWord, 0),
    n("c $", Action::ChangeToEnd, Msg::KeyChangeToEnd, 0),
    n("C", Action::ChangeToEnd, Msg::KeyChangeToEnd, 0),
    n("c c", Action::ChangeLine, Msg::KeyChangeLine, 0),
    // 取り消し。
    n("u", Action::Undo, Msg::KeyUndo, 4),
];

/// 既定のキーの全部(`BINDINGS` と vim モードの `VIM_BINDINGS`)。割り当て直し(SR-13)で、動作の名前と、その動作が
/// 使えるモードを引くのに使う。
pub fn defaults() -> impl Iterator<Item = &'static Binding> {
    BINDINGS.iter().chain(VIM_BINDINGS)
}

/// 全角の英数字・記号と `、`・`・` を、同じキーの位置の半角に直す(SR-17)。
pub fn halfwidth(c: char) -> char {
    match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        '\u{3000}' => ' ',
        '、' | '､' => ',',
        '・' | '･' => '/',
        _ => c,
    }
}

/// 端末から来たキーの名前。表の `key` と同じ形にする。
pub fn key_name(ev: &KeyEvent) -> Option<String> {
    let ctrl = ev.modifiers.contains(KeyModifiers::CONTROL);
    let alt = ev.modifiers.contains(KeyModifiers::ALT);
    let shift = ev.modifiers.contains(KeyModifiers::SHIFT);
    let mut pre = String::new();
    if ctrl {
        pre.push_str("Ctrl+");
    }
    if alt {
        pre.push_str("Alt+");
    }
    let name = match ev.code {
        KeyCode::Char(c) => {
            let c = halfwidth(c);
            if ctrl || alt {
                if shift || c.is_ascii_uppercase() {
                    pre.push_str("Shift+");
                }
                return Some(format!("{pre}{}", c.to_ascii_lowercase()));
            }
            if c == ' ' {
                return Some("Space".into());
            }
            return Some(c.to_string());
        }
        KeyCode::Enter => "Enter",
        KeyCode::Esc => "Esc",
        KeyCode::Backspace => "Backspace",
        KeyCode::Delete => "Delete",
        KeyCode::Tab if shift => "Shift+Tab",
        KeyCode::Tab => "Tab",
        KeyCode::BackTab => "Shift+Tab",
        // Shift+矢印(NV-5 の範囲の選択)。
        KeyCode::Up if shift => "Shift+Up",
        KeyCode::Down if shift => "Shift+Down",
        // Shift+←→(CE-23 のカレンダーの月)。表に無いモードでは ←→ として引き直す(`unshifted`)。
        KeyCode::Left if shift => "Shift+Left",
        KeyCode::Right if shift => "Shift+Right",
        KeyCode::Up => "Up",
        KeyCode::Down => "Down",
        KeyCode::Left => "Left",
        KeyCode::Right => "Right",
        KeyCode::Home => "Home",
        KeyCode::End => "End",
        KeyCode::PageUp => "PageUp",
        KeyCode::PageDown => "PageDown",
        _ => return None,
    };
    Some(format!("{pre}{name}"))
}

/// Shift+←→ を ←→ に戻した名前(Shift+←→ を割り当てていないモードでは、Shift の無い ←→ と同じに扱う)。
/// Shift+←→ でなければ None。
pub fn unshifted(key: &str) -> Option<String> {
    ["Left", "Right"].iter().find_map(|k| {
        key.strip_suffix(&format!("Shift+{k}"))
            .map(|pre| format!("{pre}{k}"))
    })
}

/// キーの表を引く。
pub fn lookup(table: &[Binding], mode: Mode, key: &str) -> Option<Action> {
    table
        .iter()
        .find(|b| b.mode == mode && b.key == key)
        .map(|b| b.action)
}

/// `key` が前置き(`g g` の `g`)か。
pub fn is_prefix(table: &[Binding], mode: Mode, key: &str) -> bool {
    table.iter().any(|b| {
        b.mode == mode
            && b.key
                .strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(' '))
    })
}

/// キーの見せ方(下の帯・ヘルプ)。
pub fn display(key: &str) -> String {
    key.split(' ')
        .map(|k| match k {
            "Up" => "↑".to_string(),
            "Down" => "↓".to_string(),
            "Left" => "←".to_string(),
            "Right" => "→".to_string(),
            "Backspace" => "BS".to_string(),
            "Delete" => "Del".to_string(),
            // 修飾の付いた矢印(`Shift+Left` → `Shift+←`)。
            k => arrow(k).unwrap_or_else(|| match k.strip_prefix("Ctrl+") {
                Some(c) if c.len() == 1 => format!("^{}", c.to_ascii_uppercase()),
                Some(c) => match c.strip_prefix("Shift+") {
                    Some(c) if c.len() == 1 => format!("^Shift+{}", c.to_ascii_uppercase()),
                    _ => k.to_string(),
                },
                _ => k.to_string(),
            }),
        })
        .collect()
}

/// 修飾の付いた矢印のキーの見せ方(`Shift+Left` → `Shift+←`)。修飾の付いた矢印でなければ None。
fn arrow(key: &str) -> Option<String> {
    let (pre, base) = key.rsplit_once('+')?;
    let sym = match base {
        "Up" => "↑",
        "Down" => "↓",
        "Left" => "←",
        "Right" => "→",
        _ => return None,
    };
    Some(format!("{pre}+{sym}"))
}

/// 動作の最初のキーの見せ方(表から引く)。
pub fn key_for(table: &[Binding], mode: Mode, action: Action) -> Option<String> {
    table
        .iter()
        .find(|b| b.mode == mode && b.action == action)
        .map(|b| display(b.key))
}

/// 動作の全部のキーの見せ方(ヘルプ・パレット)。表の順。
pub fn keys_of(table: &[Binding], mode: Mode, action: Action) -> Vec<String> {
    table
        .iter()
        .filter(|b| b.mode == mode && b.action == action)
        .map(|b| display(b.key))
        .collect()
}

/// 下の帯に出す「今押せるキー」(SR-1): 順位の順に、動作ごとに表の最初のキーと表示名。順位の無い大事な操作
/// (`ESSENTIAL`)はその後ろに。全部のキーはヘルプ(SR-5)に出す。
pub fn hints(table: &[Binding], mode: Mode) -> Vec<String> {
    ranked(table, mode).into_iter().map(|(_, s)| s).collect()
}

/// keyboard.essential-keys-shown・keyboard.help-key-shown: モードごとの大事な操作(tbd~keyboard.essential-marks)。
/// キーを知らない人がまず要る操作(抜ける・決める・そのモードの主な操作)と、文字を打たないモードではヘルプ。
/// 下の帯に入りきらないときは、大事でない案内から外す(80 桁でも見えるように。bands.rs)。
const ESSENTIAL: &[(Mode, &[Action])] = &[
    (Mode::Table, &[Action::Edit, Action::Quit, Action::Help]),
    (Mode::Edit, &[Action::Commit, Action::Cancel]),
    (Mode::Palette, &[Action::Run, Action::Close]),
    (
        Mode::Confirm,
        &[Action::SaveAll, Action::Back, Action::Help],
    ),
    (Mode::Detail, &[Action::Edit, Action::Close, Action::Help]),
    (
        Mode::Quit,
        &[
            Action::QuitSave,
            Action::QuitDiscard,
            Action::Back,
            Action::Help,
        ],
    ),
    (Mode::Help, &[Action::Run, Action::Close]),
    (Mode::Search, &[Action::Commit, Action::Cancel]),
    (Mode::Filter, &[Action::Commit, Action::Cancel]),
    (Mode::Settings, &[Action::Run, Action::Cancel, Action::Help]),
    (Mode::SettingsText, &[Action::Commit, Action::Cancel]),
    (
        Mode::Chips,
        &[Action::ViewSettings, Action::Close, Action::Help],
    ),
    (
        Mode::ListPick,
        &[Action::Run, Action::Commit, Action::Cancel],
    ),
    (Mode::Menu, &[Action::Run, Action::Close, Action::Help]),
    (Mode::Freq, &[Action::Run, Action::Close, Action::Help]),
    (Mode::Sorts, &[Action::Run, Action::Close, Action::Help]),
    (Mode::Relations, &[Action::Run, Action::Close, Action::Help]),
    (Mode::Drawer, &[Action::Run, Action::Close, Action::Help]),
    (Mode::FilterWin, &[Action::Run, Action::Close, Action::Help]),
    (Mode::FilterText, &[Action::Commit, Action::Cancel]),
    (
        Mode::ScreenMenu,
        &[Action::Run, Action::Close, Action::Help],
    ),
    (
        Mode::ColumnType,
        &[Action::Run, Action::Close, Action::Help],
    ),
    (Mode::Tree, &[Action::Run, Action::Close, Action::Help]),
    // ガント・カンバン・グラフの Enter は表へ移る道で「決める」ではないので、主な操作と抜ける・ヘルプ。
    (
        Mode::Gantt,
        &[
            Action::BarEarlier,
            Action::BarLater,
            Action::BarLonger,
            Action::BarShorter,
            Action::Close,
            Action::Help,
        ],
    ),
    (
        Mode::Kanban,
        &[
            Action::MoveCardLeft,
            Action::MoveCardRight,
            Action::Close,
            Action::Help,
        ],
    ),
    (
        Mode::Chart,
        &[Action::ChartKindNext, Action::Close, Action::Help],
    ),
    (Mode::Notice, &[Action::Run, Action::Close, Action::Help]),
    // vim モードの入力の欄のノーマルのモードは、入力の欄のモードの決める・やめるキーを見せる(帯は入力の欄のモードの案内)。
    (Mode::InputNormal, &[]),
    // 切り替えの一覧のヘルプのキーは窓の下の縁に出す(下の帯は数字のキーと入れる・外すキーに譲る)。
    (Mode::Switch, &[Action::Run, Action::Close]),
    (Mode::KeyChanges, &[Action::Close, Action::Help]),
];

/// モードの大事な操作(`ESSENTIAL`)。
pub fn essential(mode: Mode) -> &'static [Action] {
    ESSENTIAL
        .iter()
        .find(|(m, _)| *m == mode)
        .map_or(&[], |(_, a)| *a)
}

/// 下の帯で1つにまとめて出す2つの動作(左右へ動かすなど)と、まとめた表示名。キーは `H/L` のように並べる。
const PAIRS: &[(Mode, Action, Action, Msg)] = &[(
    Mode::Kanban,
    Action::MoveCardLeft,
    Action::MoveCardRight,
    Msg::KeyMoveCardPair,
)];

/// `hints` の並びの、動作と文字(画面ごとに案内を入れ替えるとき。gantt.band-edit-keys)。2つをまとめた案内
/// (`PAIRS`)の動作は、まとめた先の1つめの動作。
pub fn ranked(table: &[Binding], mode: Mode) -> Vec<(Action, String)> {
    let first = essential(mode);
    let pair = |a: Action| {
        PAIRS
            .iter()
            .find(|(m, x, y, _)| *m == mode && (*x == a || *y == a))
    };
    let mut shown: Vec<(usize, Action, String)> = Vec::new();
    for b in table
        .iter()
        .filter(|b| b.mode == mode && (b.rank > 0 || first.contains(&b.action)))
    {
        let (action, text, order) = match pair(b.action) {
            Some(&(_, x, y, label)) => {
                let keys: Vec<String> = [x, y]
                    .into_iter()
                    .filter_map(|a| key_for(table, mode, a))
                    .collect();
                let order = [x, y]
                    .into_iter()
                    .filter_map(|a| first.iter().position(|e| *e == a))
                    .min();
                (x, format!("{} {}", keys.join("/"), label.text()), order)
            }
            None => (
                b.action,
                format!("{} {}", display(b.key), b.text()),
                first.iter().position(|e| *e == b.action),
            ),
        };
        if shown.iter().any(|(_, a, _)| *a == action) {
            continue;
        }
        // 順位の順。順位の無い大事な操作は、その後ろに大事な操作の順で。
        let order = match b.rank {
            0 => usize::from(u8::MAX) + order.unwrap_or(0),
            r => usize::from(r),
        };
        shown.push((order, action, text));
    }
    shown.sort_by_key(|(r, _, _)| *r);
    shown.into_iter().map(|(_, a, s)| (a, s)).collect()
}

/// 前置きのキー `prefix` のあとに続けて押せるキーと表示名(SR-25)。表の順に、動作ごとに最初の並び。
/// 続きのキーは前置きを除いた残り(`g g` の前置き `g` なら `g`)。
pub fn continuations(table: &[Binding], mode: Mode, prefix: &str) -> Vec<(Action, String)> {
    let mut seen: Vec<Action> = Vec::new();
    let mut out = Vec::new();
    for b in table.iter().filter(|b| b.mode == mode) {
        let Some(rest) = b.key.strip_prefix(prefix).and_then(|r| r.strip_prefix(' ')) else {
            continue;
        };
        if seen.contains(&b.action) {
            continue;
        }
        seen.push(b.action);
        out.push((b.action, format!("{} {}", display(rest), b.text())));
    }
    out
}

/// 設定のキーの表記(`j`・`ctrl+s`・`shift+tab`・`g g`)を、表のキーの名前(`key_name` の形)に直す(SR-13)。
/// 修飾は `ctrl`・`alt`・`shift`(大文字小文字は問わない)、名前のキーは `enter`・`esc`・`tab`・`space`・
/// `backspace`・`delete`・`up`・`down`・`left`・`right`・`home`・`end`・`pageup`・`pagedown`。
/// 空白で区切ると前置きのキーの並び。読めなければ理由。
pub fn parse_key(text: &str) -> Result<String, String> {
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.is_empty() {
        return Err(Msg::KeyErrEmpty.text().into());
    }
    let keys: Result<Vec<String>, String> = parts.into_iter().map(parse_one_key).collect();
    Ok(keys?.join(" "))
}

fn parse_one_key(tok: &str) -> Result<String, String> {
    // `+` そのもの、`ctrl++` の末尾の `+` はキー。
    let (mods, base) = if tok == "+" {
        ("", "+")
    } else if let Some(m) = tok.strip_suffix("++") {
        (m, "+")
    } else {
        match tok.rfind('+') {
            Some(i) => (&tok[..i], &tok[i + 1..]),
            None => ("", tok),
        }
    };
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    for m in mods.split('+').filter(|m| !m.is_empty()) {
        match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" | "meta" => alt = true,
            "shift" => shift = true,
            _ => return Err(Msg::KeyErrModifier.fill(&[&m])),
        }
    }
    let mut pre = String::new();
    if ctrl {
        pre.push_str("Ctrl+");
    }
    if alt {
        pre.push_str("Alt+");
    }
    let mut chars = base.chars();
    if let (Some(c), None) = (chars.next(), chars.clone().next()) {
        let c = halfwidth(c);
        if c == ' ' {
            return Err(Msg::KeyErrSpace.text().into());
        }
        if ctrl || alt {
            if shift || c.is_ascii_uppercase() {
                pre.push_str("Shift+");
            }
            return Ok(format!("{pre}{}", c.to_ascii_lowercase()));
        }
        if shift {
            if c.is_ascii_alphabetic() {
                return Ok(c.to_ascii_uppercase().to_string());
            }
            return Err(Msg::KeyErrShiftChar.fill(&[&c]));
        }
        return Ok(c.to_string());
    }
    let name = match base.to_ascii_lowercase().as_str() {
        "enter" | "return" => "Enter",
        "esc" | "escape" => "Esc",
        "tab" => "Tab",
        "backtab" => {
            shift = true;
            "Tab"
        }
        "space" | "spc" => "Space",
        "backspace" | "bs" => "Backspace",
        "delete" | "del" => "Delete",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        "home" => "Home",
        "end" => "End",
        "pageup" | "pgup" => "PageUp",
        "pagedown" | "pgdn" => "PageDown",
        "" => return Err(Msg::KeyErrNoKey.fill(&[&tok])),
        _ => return Err(Msg::KeyErrUnknown.fill(&[&base])),
    };
    if name == "Space" {
        if ctrl || alt || shift {
            return Err(Msg::KeyErrSpaceModifier.text().into());
        }
        return Ok("Space".into());
    }
    if shift {
        if !matches!(name, "Tab" | "Up" | "Down" | "Left" | "Right") {
            return Err(Msg::KeyErrShiftSame.fill(&[&base.to_ascii_lowercase()]));
        }
        pre.push_str("Shift+");
    }
    Ok(format!("{pre}{name}"))
}

/// 設定のキーの名前を表の `&'static str` にする。既定の表にある名前はそれを使い、無ければ1回だけ確保する
/// (起動のときに設定の行の数だけ。表は App が終わるまで使う)。
fn intern(key: String) -> &'static str {
    match defaults().find(|b| b.key == key) {
        Some(b) => b.key,
        None => Box::leak(key.into_boxed_str()),
    }
}

/// 各モードの抜ける動作(閉じ込められないために、どのモードにも、どれか1つの動作に1本はキーを残す)。
/// 表は終了か、パレット(`q` で終了できる)のどちらか。
const EXITS: &[(Mode, &[Action])] = &[
    (Mode::Table, &[Action::Quit, Action::Palette]),
    (Mode::Help, &[Action::Close]),
    (Mode::Palette, &[Action::Close]),
    (Mode::Detail, &[Action::Close]),
    (Mode::Confirm, &[Action::Back]),
    (Mode::Quit, &[Action::Back]),
    (Mode::Edit, &[Action::Cancel]),
    (Mode::Search, &[Action::Cancel]),
    (Mode::Filter, &[Action::Cancel]),
    (Mode::Settings, &[Action::Cancel]),
    (Mode::SettingsText, &[Action::Cancel]),
    (Mode::Chips, &[Action::Close]),
    (Mode::Notice, &[Action::Close]),
    (Mode::ListPick, &[Action::Cancel]),
    (Mode::Menu, &[Action::Close]),
    (Mode::Freq, &[Action::Close]),
    (Mode::Sorts, &[Action::Close]),
    (Mode::Relations, &[Action::Close]),
    (Mode::Drawer, &[Action::Close]),
    (Mode::FilterWin, &[Action::Close]),
    (Mode::FilterText, &[Action::Cancel]),
    (Mode::ScreenMenu, &[Action::Close]),
    (Mode::ColumnType, &[Action::Close]),
    (Mode::Tree, &[Action::Close]),
    (Mode::Gantt, &[Action::Close]),
    (Mode::Kanban, &[Action::Close]),
    (Mode::Chart, &[Action::Close]),
    (Mode::Switch, &[Action::Close]),
    (Mode::KeyChanges, &[Action::Close]),
];

/// モードの抜ける動作(`EXITS`)。vim モードの入力の欄では、挿入のモードでこの動作のキー(既定は Esc)を押すと
/// ノーマルのモードに移る(screen.vim-input-modes。vim.rs)。
pub fn exits(mode: Mode) -> &'static [Action] {
    EXITS
        .iter()
        .find(|(m, _)| *m == mode)
        .map_or(&[], |(_, a)| *a)
}

/// 割り当て直しで抜ける動作のキーが0本になったら、その動作の既定のキーを戻して警告する
/// (外す・置き換える設定を当てない)。戻すキーに当てた別の動作と、戻すキーを前置きにする並びは外す。
fn keep_exits(table: &mut Vec<Binding>, warnings: &mut Vec<String>) {
    for &(m, actions) in EXITS {
        if table
            .iter()
            .any(|b| b.mode == m && actions.contains(&b.action))
        {
            continue;
        }
        let mut back = Vec::new();
        for d in BINDINGS
            .iter()
            .filter(|b| b.mode == m && actions.contains(&b.action))
        {
            table.retain(|b| {
                !(b.mode == m
                    && (b.key == d.key
                        || b.key
                            .strip_prefix(d.key)
                            .is_some_and(|r| r.starts_with(' '))))
            });
            table.push(d.clone());
            back.push(format!("`{}`", display(d.key)));
        }
        let sep = Msg::ListSep.text();
        let names = actions
            .iter()
            .map(|a| a.name())
            .collect::<Vec<_>>()
            .join(&format!("`{sep}`"));
        warnings.push(Msg::RebindExitKept.fill(&[&m.label(), &names, &back.join(sep)]));
    }
}

/// 設定の `(モード, キーの表記, 動作の名前か "none")` で表を上書きする(SR-13)。
/// 知らないモード・キー・動作、そのモードで使えない動作、同じモードで重なる割り当て(SR-16)は
/// 警告の文にして当てない。`"none"` を先に当て(外してから足せる)、残りを当てる。
/// 同じキーに別の動作を書けば、そのキーの既定の動作を置き換える。各モードの抜ける動作(`EXITS`)の
/// キーが0本になる設定は当てず、既定のキーを残して警告する。設定の中で同じモードの同じキー
/// (表記の違う `ctrl+n` と `control+n` など)に2つ以上の動作を書いたら、どれも当てない(TOML の表は順を持たない)。
pub fn rebind(table: &mut Vec<Binding>, binds: &[(String, String, String)]) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut parsed: Vec<(Mode, String, &str, String)> = Vec::new();
    for (mode, key, action) in binds {
        let at = format!("keys.{mode}.{key}");
        let Some(m) = Mode::by_name(mode) else {
            let names: Vec<&str> = Mode::ALL.iter().map(|m| m.name()).collect();
            warnings.push(Msg::RebindUnknownMode.fill(&[mode, &names.join(", ")]));
            continue;
        };
        let k = match parse_key(key) {
            Ok(k) => k,
            Err(e) => {
                warnings.push(Msg::RebindBadKey.fill(&[&at, &e]));
                continue;
            }
        };
        if m.takes_text() && k.contains(' ') {
            warnings.push(Msg::RebindNoPrefix.fill(&[&at, &m.label()]));
            continue;
        }
        parsed.push((m, k, action.as_str(), at));
    }
    // 外す
    for (m, k, a, _) in &parsed {
        if *a == "none" {
            table.retain(|b| !(b.mode == *m && b.key == k));
        }
    }
    // 足す・置き換える
    let assigns: Vec<(Mode, String, &str, String)> =
        parsed.into_iter().filter(|p| p.2 != "none").collect();
    let mut warned: Vec<(Mode, String)> = Vec::new();
    for (m, k, a, at) in &assigns {
        let (m, k, a) = (*m, k.clone(), *a);
        let Some(action) = Action::by_name(a) else {
            warnings.push(Msg::RebindUnknownAction.fill(&[at, &a]));
            continue;
        };
        // vim モードのキー(`VIM_BINDINGS`)の動作も、そのモードで割り当て直せる(screen.vim-remap)。
        let Some(def) = defaults().find(|b| b.mode == m && b.action == action) else {
            warnings.push(Msg::RebindNotInMode.fill(&[at, &a, &m.label()]));
            continue;
        };
        let same: Vec<&str> = assigns
            .iter()
            .filter(|o| o.0 == m && o.1 == k)
            .map(|o| o.3.as_str())
            .collect();
        if same.len() > 1 {
            if !warned.iter().any(|(wm, wk)| *wm == m && *wk == k) {
                warned.push((m, k.clone()));
                let places = same
                    .iter()
                    .map(|s| format!("`{s}`"))
                    .collect::<Vec<_>>()
                    .join(Msg::ListSep.text());
                warnings.push(Msg::RebindSameKey.fill(&[&places, &m.label(), &display(&k)]));
            }
            continue;
        }
        // 前置きとぶつかる(`g` と `g g`): 1つのキーが動作と前置きを兼ねるので当てない(SR-16)。
        let clash = table.iter().find(|b| {
            b.mode == m
                && b.key != k
                && (b
                    .key
                    .strip_prefix(k.as_str())
                    .is_some_and(|r| r.starts_with(' '))
                    || k.strip_prefix(b.key).is_some_and(|r| r.starts_with(' ')))
        });
        if let Some(c) = clash {
            warnings.push(Msg::RebindPrefixClash.fill(&[
                at,
                &m.label(),
                &display(c.key),
                &c.action.name(),
            ]));
            continue;
        }
        let nb = Binding {
            mode: m,
            key: intern(k),
            action,
            label: def.label,
            section: def.section,
            rank: def.rank,
            msg: def.msg,
            section_msg: def.section_msg,
        };
        match table.iter_mut().find(|b| b.mode == m && b.key == nb.key) {
            Some(b) => *b = nb,
            None => table.push(nb),
        }
    }
    keep_exits(table, &mut warnings);
    warnings
}

#[cfg(test)]
#[path = "test_keymap.rs"]
mod tests;
