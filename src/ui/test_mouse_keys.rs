//! マウスで押せる所と、同じ結果になるキーの動作の対応表(keyboard.mouse-has-key)。
//!
//! マウスで押せる所(クリック・右クリック・ホイール・ドラッグの当たりを決める関数ごとに、押せる所)ごとに、同じ結果に
//! なる動作を並べ、どの動作にもその画面のモードの既定のキーがあることを確かめる。マウスの関数(名前が `click`・
//! `*_click`・`*_at`・`*wheel*`・`drag*` のもの)をソースから拾い、この表にも、マウスでないものの一覧にも無い
//! 関数があれば落ちる(押せる所を足したら、この表に行を足す)。

use super::keymap::{key_for, Action, Mode, BINDINGS};
use std::collections::BTreeSet;
use std::path::Path;

/// (当たりを決める関数, 押せる所, その画面のモード, 同じ結果になる動作)。
const PLACES: &[(&str, &str, Mode, &[Action])] = &[
    // ---- app.rs(click・wheel・hwheel・shift_wheel) ----
    (
        "click",
        "編集中の入力の外(候補・カレンダーの外)のクリックで確定",
        Mode::Edit,
        &[Action::Commit],
    ),
    (
        "click",
        "検索の欄で打っているときの欄の外のクリックで欄を抜ける",
        Mode::Filter,
        &[Action::Commit],
    ),
    (
        "click",
        "通知の欄を選んでいるときの欄の外のクリックで表へ戻る",
        Mode::Notice,
        &[Action::Close],
    ),
    (
        "wheel",
        "表のホイール(上下の行へ)",
        Mode::Table,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "保存の確認のホイール(前後のファイル)",
        Mode::Confirm,
        &[Action::PrevFile, Action::NextFile],
    ),
    (
        "wheel",
        "ヘルプのホイール(本文を流す)",
        Mode::Help,
        &[Action::Up, Action::Down, Action::PageUp, Action::PageDown],
    ),
    (
        "wheel",
        "詳細の表示のホイール",
        Mode::Detail,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "ビューの設定の画面のホイール",
        Mode::Settings,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "操作の一覧の窓のホイール",
        Mode::Menu,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "頻度表の窓のホイール",
        Mode::Freq,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "並べ替えの窓のホイール",
        Mode::Sorts,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "表の一覧の引き出しのホイール",
        Mode::Drawer,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "画面の型のメニューの窓のホイール",
        Mode::ScreenMenu,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "切り替えの一覧の窓のホイール",
        Mode::Switch,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "列の型の窓のホイール",
        Mode::ColumnType,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "絞り込みの窓のホイール",
        Mode::FilterWin,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "関係マップのホイール(表を上下に選ぶ)",
        Mode::Relations,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "木の画面のホイール(行の操作の窓の中も)",
        Mode::Tree,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "ガントの画面のホイール(行を上下)",
        Mode::Gantt,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "カンバンの画面のホイール(札を上下)",
        Mode::Kanban,
        &[Action::Up, Action::Down],
    ),
    (
        "wheel",
        "グラフの画面のホイール(選びを動かす)",
        Mode::Chart,
        &[Action::Up, Action::Down],
    ),
    (
        "hwheel",
        "表の横のホイール(左右の列へ)",
        Mode::Table,
        &[Action::Left, Action::Right],
    ),
    (
        "hwheel",
        "ガントの横のホイール(時間軸を動かす)",
        Mode::Gantt,
        &[Action::Left, Action::Right],
    ),
    (
        "hwheel",
        "カンバンの横のホイール(レーンを移る)",
        Mode::Kanban,
        &[Action::Left, Action::Right],
    ),
    (
        "hwheel",
        "グラフの横のホイール(選びを左右)",
        Mode::Chart,
        &[Action::Left, Action::Right],
    ),
    (
        "shift_wheel",
        "表の shift+ホイール(横へ)",
        Mode::Table,
        &[Action::Left, Action::Right],
    ),
    (
        "shift_wheel",
        "ガントの shift+ホイール(時間軸を動かす)",
        Mode::Gantt,
        &[Action::Left, Action::Right],
    ),
    (
        "shift_wheel",
        "カンバンの shift+ホイール(レーンを移る)",
        Mode::Kanban,
        &[Action::Left, Action::Right],
    ),
    (
        "shift_wheel",
        "グラフの shift+ホイール(縦のホイールと同じ)",
        Mode::Chart,
        &[Action::Up, Action::Down],
    ),
    (
        "shift_wheel",
        "ほかの画面と窓の shift+ホイール(縦のホイールと同じ)",
        Mode::Help,
        &[Action::Up, Action::Down],
    ),
    // ---- menu.rs ----
    (
        "right_click",
        "表のセルの右クリック(そのセルを選んで操作の一覧)",
        Mode::Table,
        &[
            Action::Up,
            Action::Down,
            Action::Left,
            Action::Right,
            Action::Menu,
        ],
    ),
    (
        "right_click",
        "操作の一覧を開いている間のセルの右クリック(閉じて開き直す)",
        Mode::Menu,
        &[Action::Close],
    ),
    (
        "menu_click",
        "操作の一覧の窓の下の縁のキー",
        Mode::Menu,
        &[Action::Run, Action::Close],
    ),
    (
        "menu_click",
        "操作の一覧の項目",
        Mode::Menu,
        &[Action::Up, Action::Down, Action::Run],
    ),
    (
        "menu_click",
        "操作の一覧の窓の外",
        Mode::Menu,
        &[Action::Close],
    ),
    // ---- grid.rs ----
    (
        "drag",
        "列の見出しの境界のドラッグ(列の幅を変える)",
        Mode::Table,
        &[
            Action::Left,
            Action::Right,
            Action::Narrower,
            Action::Wider,
            Action::NarrowerNote,
            Action::WiderNote,
        ],
    ),
    // ---- bands.rs ----
    (
        "crumb_part_at",
        "ヘッダーのパンくずの表の名前(表の一覧の引き出し)",
        Mode::Table,
        &[Action::WsDrawer],
    ),
    (
        "crumb_part_at",
        "ヘッダーのパンくずの範囲の名前(切り替えの一覧)",
        Mode::Table,
        &[Action::WsSwitch],
    ),
    (
        "crumb_part_at",
        "関係マップのパンくずの表の名前(表に戻って引き出し)",
        Mode::Relations,
        &[Action::WsDrawer],
    ),
    (
        "crumb_part_at",
        "関係マップのパンくずの範囲の名前",
        Mode::Relations,
        &[Action::WsSwitch],
    ),
    (
        "crumb_part_at",
        "木の画面のパンくずの表の名前",
        Mode::Tree,
        &[Action::WsDrawer],
    ),
    (
        "crumb_part_at",
        "木の画面のパンくずの範囲の名前",
        Mode::Tree,
        &[Action::WsSwitch],
    ),
    (
        "crumb_part_at",
        "ガントの画面のパンくずの表の名前",
        Mode::Gantt,
        &[Action::WsDrawer],
    ),
    (
        "crumb_part_at",
        "ガントの画面のパンくずの範囲の名前",
        Mode::Gantt,
        &[Action::WsSwitch],
    ),
    (
        "crumb_part_at",
        "カンバンの画面のパンくずの表の名前",
        Mode::Kanban,
        &[Action::WsDrawer],
    ),
    (
        "crumb_part_at",
        "カンバンの画面のパンくずの範囲の名前",
        Mode::Kanban,
        &[Action::WsSwitch],
    ),
    (
        "crumb_part_at",
        "グラフの画面のパンくずの表の名前",
        Mode::Chart,
        &[Action::WsDrawer],
    ),
    (
        "crumb_part_at",
        "グラフの画面のパンくずの範囲の名前",
        Mode::Chart,
        &[Action::WsSwitch],
    ),
    (
        "crumb_part_at",
        "引き出しを開いている間のパンくずの範囲の名前(切り替えの一覧へ)",
        Mode::Drawer,
        &[Action::WsSwitch],
    ),
    (
        "crumb_part_at",
        "切り替えの一覧を開いている間のパンくずの範囲の名前(閉じる)",
        Mode::Switch,
        &[Action::Close],
    ),
    (
        "crumb_part_at",
        "切り替えの一覧を開いている間のパンくずの表の名前(引き出しへ)",
        Mode::Switch,
        &[Action::WsDrawer],
    ),
    (
        "header_button_at",
        "ヘッダーの画面の型のボタン ▦ 表 ▾",
        Mode::Table,
        &[Action::ScreenMenu],
    ),
    (
        "header_button_at",
        "ヘッダーの切り替えのボタン W ⇄",
        Mode::Table,
        &[Action::WsSwitch],
    ),
    (
        "header_button_at",
        "ヘッダーの設定のボタン ⚙ 設定",
        Mode::Table,
        &[Action::ViewSettings],
    ),
    (
        "header_button_at",
        "ヘッダーの「+ 新規」(ビューの帯を出さないとき)",
        Mode::Table,
        &[Action::NewNote],
    ),
    (
        "header_button_at",
        "関係マップのヘッダーの画面の型のボタン",
        Mode::Relations,
        &[Action::ScreenMenu],
    ),
    (
        "header_button_at",
        "関係マップのヘッダーの切り替えのボタン",
        Mode::Relations,
        &[Action::WsSwitch],
    ),
    (
        "header_button_at",
        "関係マップのヘッダーの設定のボタン",
        Mode::Relations,
        &[Action::ViewSettings],
    ),
    (
        "header_button_at",
        "関係マップのヘッダーの「+ 新規」",
        Mode::Relations,
        &[Action::NewNote],
    ),
    (
        "header_button_at",
        "木の画面のヘッダーの画面の型のボタン",
        Mode::Tree,
        &[Action::ScreenMenu],
    ),
    (
        "header_button_at",
        "木の画面のヘッダーの切り替えのボタン",
        Mode::Tree,
        &[Action::WsSwitch],
    ),
    (
        "header_button_at",
        "木の画面のヘッダーの設定のボタン",
        Mode::Tree,
        &[Action::ViewSettings],
    ),
    (
        "header_button_at",
        "木の画面のヘッダーの「+ 新規」",
        Mode::Tree,
        &[Action::NewNote],
    ),
    (
        "header_button_at",
        "ガントの画面のヘッダーの画面の型のボタン",
        Mode::Gantt,
        &[Action::ScreenMenu],
    ),
    (
        "header_button_at",
        "ガントの画面のヘッダーの切り替えのボタン",
        Mode::Gantt,
        &[Action::WsSwitch],
    ),
    (
        "header_button_at",
        "ガントの画面のヘッダーの設定のボタン",
        Mode::Gantt,
        &[Action::ViewSettings],
    ),
    (
        "header_button_at",
        "ガントの画面のヘッダーの「+ 新規」",
        Mode::Gantt,
        &[Action::NewNote],
    ),
    (
        "header_button_at",
        "カンバンの画面のヘッダーの画面の型のボタン",
        Mode::Kanban,
        &[Action::ScreenMenu],
    ),
    (
        "header_button_at",
        "カンバンの画面のヘッダーの切り替えのボタン",
        Mode::Kanban,
        &[Action::WsSwitch],
    ),
    (
        "header_button_at",
        "カンバンの画面のヘッダーの設定のボタン",
        Mode::Kanban,
        &[Action::ViewSettings],
    ),
    (
        "header_button_at",
        "カンバンの画面のヘッダーの「+ 新規」",
        Mode::Kanban,
        &[Action::NewNote],
    ),
    (
        "header_button_at",
        "グラフの画面のヘッダーの画面の型のボタン",
        Mode::Chart,
        &[Action::ScreenMenu],
    ),
    (
        "header_button_at",
        "グラフの画面のヘッダーの切り替えのボタン",
        Mode::Chart,
        &[Action::WsSwitch],
    ),
    (
        "header_button_at",
        "グラフの画面のヘッダーの設定のボタン",
        Mode::Chart,
        &[Action::ViewSettings],
    ),
    (
        "header_button_at",
        "グラフの画面のヘッダーの「+ 新規」",
        Mode::Chart,
        &[Action::NewNote],
    ),
    (
        "tab_at",
        "ビューの帯のタブ(折り返したタブの行も)",
        Mode::Table,
        &[Action::PrevView, Action::NextView],
    ),
    (
        "view_button_at",
        "ビューの帯の「絞り込み」のボタン",
        Mode::Table,
        &[Action::FilterMenu],
    ),
    (
        "view_button_at",
        "ビューの帯の「並べ替え」のボタン",
        Mode::Table,
        &[Action::SortMenu],
    ),
    (
        "view_button_at",
        "ビューの帯の「分類」のボタン(設定の画面を開く)",
        Mode::Table,
        &[Action::ViewSettings],
    ),
    (
        "view_button_at",
        "ビューの帯の「分類」のボタン(設定の画面で分類の区画へ)",
        Mode::Settings,
        &[Action::GoToSection(4)],
    ),
    (
        "view_button_at",
        "ビューの帯の「列」のボタン(設定の画面を開く)",
        Mode::Table,
        &[Action::ViewSettings],
    ),
    (
        "view_button_at",
        "ビューの帯の「列」のボタン(設定の画面で列の区画へ)",
        Mode::Settings,
        &[Action::GoToSection(1)],
    ),
    (
        "new_button_at",
        "ビューの帯の右の端の「+ 新規」",
        Mode::Table,
        &[Action::NewNote],
    ),
    (
        "new_button_at",
        "関係マップの窓の上の縁の「+ 新規」",
        Mode::Relations,
        &[Action::NewNote],
    ),
    (
        "bar_at",
        "ビューの帯の検索の欄",
        Mode::Table,
        &[Action::QuickFilter],
    ),
    (
        "chip_at",
        "設定の帯の項目(帯へ移る)",
        Mode::Table,
        &[Action::FocusChips],
    ),
    (
        "chip_at",
        "設定の帯の項目(選んで外す)",
        Mode::Chips,
        &[Action::Left, Action::Right, Action::RemoveItem],
    ),
    (
        "problems_at",
        "下の帯の問題の数(問題のある行だけ)",
        Mode::Table,
        &[Action::ProblemsOnly],
    ),
    (
        "routine_at",
        "下の帯のルーチンの回の数(作る回を確かめる)",
        Mode::Table,
        &[Action::RoutineRuns],
    ),
    (
        "proposals_at",
        "下の帯の AI の案の数(案を並べる)",
        Mode::Table,
        &[Action::AiProposals],
    ),
    // ---- view.rs ----
    (
        "tree_mark_at",
        "名前の欄の親子の ▾/▸ の印",
        Mode::Table,
        &[Action::Up, Action::Down, Action::ToggleTree],
    ),
    (
        "ghost_mark_at",
        "添えた薄い行の ▾/▸ の印",
        Mode::Table,
        &[Action::Up, Action::Down, Action::ToggleTree],
    ),
    (
        "boundary_at",
        "列の見出しの境界(ドラッグの始まり)",
        Mode::Table,
        &[
            Action::Left,
            Action::Right,
            Action::Narrower,
            Action::Wider,
            Action::NarrowerNote,
            Action::WiderNote,
        ],
    ),
    (
        "type_mark_at",
        "列の見出しの型の印(列の型の窓)",
        Mode::Table,
        &[Action::Left, Action::Right, Action::ColumnType],
    ),
    (
        "header_at",
        "列の見出し(一時的な並べ替え)",
        Mode::Table,
        &[Action::Left, Action::Right, Action::Sort],
    ),
    (
        "click",
        "表のセル(選んでいないセルを選ぶ)",
        Mode::Table,
        &[Action::Up, Action::Down, Action::Left, Action::Right],
    ),
    (
        "click",
        "選んでいる行のセル(編集・見出しの行は開閉)",
        Mode::Table,
        &[Action::Edit],
    ),
    (
        "click",
        "選んでいる行の名前・file.name のセル(エディタで開く)",
        Mode::Table,
        &[Action::OpenEditor],
    ),
    (
        "name_text_at",
        "選んでいる行の名前の字(字下げ・親子の線・印を除いた所。エディタで開く)",
        Mode::Table,
        &[Action::OpenEditor],
    ),
    (
        "click",
        "選んでいる URL のセル(ブラウザで開く)",
        Mode::Table,
        &[Action::OpenUrl],
    ),
    // ---- new_note.rs ----
    (
        "note_click",
        "新しいノートの窓の欄の行(その欄へ移る)",
        Mode::Edit,
        &[Action::Commit, Action::CommitPrev],
    ),
    (
        "note_click",
        "新しいノートの窓のキーの行",
        Mode::Edit,
        &[
            Action::Commit,
            Action::CreateNote,
            Action::CommitPrev,
            Action::Cancel,
            Action::CreateNoteEdit,
        ],
    ),
    (
        "note_click",
        "新しいノートの窓の欄の行(リストの欄から)",
        Mode::ListPick,
        &[Action::Commit, Action::CommitPrev],
    ),
    (
        "note_click",
        "新しいノートの窓のキーの行(リストの欄)",
        Mode::ListPick,
        &[
            Action::Run,
            Action::Commit,
            Action::CommitPrev,
            Action::Cancel,
        ],
    ),
    (
        "button_at",
        "ビューの帯と関係マップの「+ 新規」",
        Mode::Table,
        &[Action::NewNote],
    ),
    // ---- notices.rs ----
    (
        "notice_click",
        "通知の欄の項目(欄へ移って選ぶ)",
        Mode::Table,
        &[Action::FocusNotice],
    ),
    (
        "notice_click",
        "通知の欄のほかの項目",
        Mode::Notice,
        &[Action::Left, Action::Right],
    ),
    (
        "notice_click",
        "通知の欄の選んでいる項目(そこへ移る)",
        Mode::Notice,
        &[Action::Run],
    ),
    // ---- key_notice.rs ----
    (
        "key_changes_click",
        "キーの変更の窓の下の縁のキー",
        Mode::KeyChanges,
        &[Action::Close, Action::Down, Action::Help],
    ),
    (
        "key_changes_click",
        "キーの変更の窓の外",
        Mode::KeyChanges,
        &[Action::Close],
    ),
    // ---- switch.rs ----
    (
        "switcher_click",
        "切り替えの一覧の窓の下の縁のキー",
        Mode::Switch,
        &[
            Action::Run,
            Action::WsFavorite,
            Action::RemoveItem,
            Action::Close,
            Action::Help,
        ],
    ),
    (
        "switcher_click",
        "切り替えの一覧の行",
        Mode::Switch,
        &[Action::Up, Action::Down, Action::Run],
    ),
    (
        "switcher_click",
        "切り替えの一覧の窓の外",
        Mode::Switch,
        &[Action::Close],
    ),
    // ---- drawer.rs ----
    (
        "drawer_click",
        "引き出しの下の縁のキー",
        Mode::Drawer,
        &[Action::Run, Action::Close],
    ),
    (
        "drawer_click",
        "引き出しの行(表・ページ)",
        Mode::Drawer,
        &[Action::Up, Action::Down, Action::Run],
    ),
    (
        "drawer_click",
        "引き出しの外(ヘッダーのボタンを含む)",
        Mode::Drawer,
        &[Action::Close],
    ),
    // ---- screen_menu.rs ----
    (
        "screen_menu_click",
        "画面の型のメニューの下の縁のキー",
        Mode::ScreenMenu,
        &[Action::Run, Action::Close, Action::Help],
    ),
    (
        "screen_menu_click",
        "画面の型のメニューの行",
        Mode::ScreenMenu,
        &[Action::Up, Action::Down, Action::Run],
    ),
    (
        "screen_menu_click",
        "画面の型のメニューの窓の外",
        Mode::ScreenMenu,
        &[Action::Close],
    ),
    // ---- type_menu.rs ----
    (
        "type_menu_click",
        "列の型の窓の行",
        Mode::ColumnType,
        &[Action::Up, Action::Down, Action::Run],
    ),
    (
        "type_menu_click",
        "列の型の窓の外",
        Mode::ColumnType,
        &[Action::Close],
    ),
    // ---- freq.rs ----
    (
        "freq_click",
        "頻度表の項目(その値で絞る)",
        Mode::Freq,
        &[Action::Up, Action::Down, Action::Run],
    ),
    ("freq_click", "頻度表の窓の外", Mode::Freq, &[Action::Close]),
    // ---- sorts.rs ----
    (
        "sorts_click",
        "並べ替えの窓の下の縁のキー",
        Mode::Sorts,
        &[Action::Run, Action::Close],
    ),
    (
        "sorts_click",
        "並べ替えの窓の決まり・足す・既定に戻すの行",
        Mode::Sorts,
        &[Action::Up, Action::Down, Action::Run],
    ),
    (
        "sorts_click",
        "並べ替えの決まりの行の右の ×",
        Mode::Sorts,
        &[Action::Up, Action::Down, Action::RemoveItem],
    ),
    (
        "sorts_click",
        "並べ替えの窓の外",
        Mode::Sorts,
        &[Action::Close],
    ),
    // ---- filters.rs ----
    (
        "cell_at",
        "絞り込みの条件の行の欄(列・比べ方・値)",
        Mode::FilterWin,
        &[Action::Left, Action::Right],
    ),
    (
        "filters_click",
        "絞り込みの窓の下の縁のキー",
        Mode::FilterWin,
        &[
            Action::Run,
            Action::RemoveItem,
            Action::Close,
            Action::Commit,
        ],
    ),
    (
        "filters_click",
        "絞り込みの条件の行(欄を選んで直す)",
        Mode::FilterWin,
        &[
            Action::Up,
            Action::Down,
            Action::Left,
            Action::Right,
            Action::Run,
        ],
    ),
    (
        "filters_click",
        "絞り込みの条件の行の右の ×",
        Mode::FilterWin,
        &[Action::Up, Action::Down, Action::RemoveItem],
    ),
    (
        "filters_click",
        "絞り込みの窓の値の一覧の行(チェック)",
        Mode::FilterWin,
        &[Action::Up, Action::Down, Action::Toggle],
    ),
    (
        "filters_click",
        "絞り込みの窓の「[ 決める ]」の行",
        Mode::FilterWin,
        &[Action::Up, Action::Down, Action::Commit],
    ),
    (
        "filters_click",
        "絞り込みの窓の外",
        Mode::FilterWin,
        &[Action::Close],
    ),
    (
        "filters_click",
        "絞り込みの値の入力の窓の下の縁のキー",
        Mode::FilterText,
        &[Action::Commit, Action::Cancel],
    ),
    (
        "filters_click",
        "絞り込みの値の入力中の窓の外",
        Mode::FilterText,
        &[Action::Cancel],
    ),
    // ---- listpick.rs ----
    (
        "pick_click",
        "リストの選択の窓の下の縁のキー",
        Mode::ListPick,
        &[Action::Run, Action::Commit, Action::Cancel],
    ),
    (
        "pick_click",
        "リストの選択の候補の行(付け外し)",
        Mode::ListPick,
        &[Action::ListUp, Action::ListDown, Action::Run],
    ),
    (
        "pick_click",
        "リストの選択の「[ 決める ]」の行",
        Mode::ListPick,
        &[Action::ListDown, Action::Commit],
    ),
    // ---- list.rs ----
    (
        "list_click",
        "入力の候補のリストの項目(選んで確定)",
        Mode::Edit,
        &[Action::ListUp, Action::ListDown, Action::Commit],
    ),
    (
        "list_click",
        "入力の候補の窓の下の縁のキー",
        Mode::Edit,
        &[Action::Commit, Action::Cancel],
    ),
    // ---- calendar.rs ----
    (
        "calendar_click",
        "カレンダーの日",
        Mode::Edit,
        &[
            Action::CursorLeft,
            Action::CursorRight,
            Action::ListUp,
            Action::ListDown,
        ],
    ),
    (
        "calendar_click",
        "カレンダーの時刻の欄と [-] [+]",
        Mode::Edit,
        &[Action::TimeFocus, Action::ListUp, Action::ListDown],
    ),
    // ---- settings_view.rs ----
    (
        "settings_click",
        "設定の画面の上の右のボタン(反映・取り消し)",
        Mode::Settings,
        &[Action::NextSection, Action::Run, Action::Cancel],
    ),
    (
        "settings_click",
        "設定の画面の下のボタン(既定に戻す・ビューの保存など)",
        Mode::Settings,
        &[Action::NextSection, Action::Run],
    ),
    (
        "settings_click",
        "設定の画面の左の区画の一覧",
        Mode::Settings,
        &[Action::Up, Action::Down, Action::GoToSection(1)],
    ),
    (
        "settings_click",
        "設定の画面の右の項目と選び手の行",
        Mode::Settings,
        &[Action::Up, Action::Down, Action::Run, Action::Toggle],
    ),
    // ---- detail.rs ----
    (
        "detail_click",
        "詳細の表示の項目の行",
        Mode::Detail,
        &[Action::Up, Action::Down],
    ),
    (
        "detail_click",
        "詳細の表示の選んでいる項目の URL の値",
        Mode::Detail,
        &[Action::OpenUrl],
    ),
    // ---- help.rs ----
    (
        "help_wheel",
        "ヘルプのホイール(本文を流す)",
        Mode::Help,
        &[Action::Up, Action::Down, Action::PageUp, Action::PageDown],
    ),
    (
        "help_click",
        "ヘルプの項目",
        Mode::Help,
        &[Action::Up, Action::Down],
    ),
    (
        "help_click",
        "ヘルプの選んでいる項目(実行)",
        Mode::Help,
        &[Action::Run],
    ),
    // ---- folder_tree.rs ----
    (
        "tree_click",
        "木の画面の狭いときのタブの行(欄の切り替え)",
        Mode::Tree,
        &[Action::NextSection],
    ),
    (
        "tree_click",
        "木の画面のフォルダの行",
        Mode::Tree,
        &[Action::Up, Action::Down],
    ),
    (
        "tree_click",
        "木の画面のフォルダの開閉の印",
        Mode::Tree,
        &[Action::Toggle, Action::Left, Action::Right],
    ),
    (
        "tree_click",
        "木の画面の右の欄の行",
        Mode::Tree,
        &[Action::NextSection, Action::Up, Action::Down],
    ),
    (
        "tree_click",
        "木の画面の選んでいる行(表のその行へ)",
        Mode::Tree,
        &[Action::Run],
    ),
    (
        "tree_click",
        "木の画面の行の操作の窓の項目",
        Mode::Tree,
        &[Action::Up, Action::Down, Action::Run],
    ),
    (
        "tree_click",
        "木の画面の行の操作の窓の外",
        Mode::Tree,
        &[Action::Close],
    ),
    (
        "url_at",
        "木の画面の選んでいる行の URL の値",
        Mode::Tree,
        &[Action::OpenUrl],
    ),
    // ---- gantt.rs ----
    (
        "gantt_click",
        "ガントの操作の帯の ◀ ▶",
        Mode::Gantt,
        &[Action::Left, Action::Right],
    ),
    (
        "gantt_click",
        "ガントの操作の帯の単位(日・週・月)",
        Mode::Gantt,
        &[Action::ZoomIn, Action::ZoomOut],
    ),
    (
        "gantt_click",
        "ガントの操作の帯の「今日」",
        Mode::Gantt,
        &[Action::Today],
    ),
    (
        "gantt_click",
        "ガントの操作の帯の期間(今週・今月・四半期・全体)",
        Mode::Gantt,
        &[Action::GanttRange],
    ),
    (
        "gantt_click",
        "ガントの行",
        Mode::Gantt,
        &[Action::Up, Action::Down],
    ),
    (
        "gantt_click",
        "ガントの選んでいる行(表のその行へ)",
        Mode::Gantt,
        &[Action::Run],
    ),
    (
        "gantt_hwheel",
        "ガントの横のホイール(時間軸を動かす)",
        Mode::Gantt,
        &[Action::Left, Action::Right],
    ),
    // ---- kanban.rs ----
    (
        "kanban_click",
        "カンバンのレーンの見出し",
        Mode::Kanban,
        &[Action::Left, Action::Right],
    ),
    (
        "kanban_click",
        "カンバンの札",
        Mode::Kanban,
        &[Action::Left, Action::Right, Action::Up, Action::Down],
    ),
    (
        "kanban_click",
        "カンバンの選んでいる札(表のその行へ)",
        Mode::Kanban,
        &[Action::Run],
    ),
    (
        "kanban_hwheel",
        "カンバンの横のホイール(レーンを移る)",
        Mode::Kanban,
        &[Action::Left, Action::Right],
    ),
    // ---- chart.rs ----
    (
        "chart_click",
        "グラフの項目(棒・点・ヒートマップのマス)",
        Mode::Chart,
        &[Action::Up, Action::Down, Action::Left, Action::Right],
    ),
    (
        "chart_click",
        "グラフの選んでいる項目(Enter と同じ)",
        Mode::Chart,
        &[Action::Run],
    ),
    // ---- relmap.rs ----
    (
        "relmap_click",
        "関係マップの一覧・盤の表の箱",
        Mode::Relations,
        &[Action::Up, Action::Down],
    ),
    (
        "relmap_click",
        "関係マップの選んでいる表(その表を開く)",
        Mode::Relations,
        &[Action::Run],
    ),
    (
        "relmap_click",
        "関係マップのつながりの線・行",
        Mode::Relations,
        &[Action::Left, Action::Right],
    ),
    (
        "relmap_click",
        "関係マップの下のつながった行(そのノートを開く)",
        Mode::Relations,
        &[Action::NextSection, Action::Up, Action::Down, Action::Run],
    ),
    // ---- stack.rs(並べた表の区画の外のクリック) ----
    (
        "stack_point",
        "並べた表のほかの表の行・見出しの行(その表へ移る)",
        Mode::Table,
        &[Action::StackDown, Action::StackUp, Action::Up, Action::Down],
    ),
    (
        "stack_point",
        "並べた表の下の帯の問題の数",
        Mode::Table,
        &[Action::ProblemsOnly],
    ),
    (
        "stack_point",
        "編集中にほかの並べた表をクリック(確定して移る)",
        Mode::Edit,
        &[Action::Commit],
    ),
];

/// 名前はマウスの関数の形だが、マウスで押せる所ではない関数(と理由)。
const NOT_PLACES: &[(&str, &str)] = &[
    ("parse_datetime_at", "日時の字を読む"),
    ("today_now_at", "時計"),
    ("peek_at", "式の読み手の先読み"),
    ("routine_poll_at", "ルーチンの回を数え直す時刻"),
    ("open_edit_at", "キーと詳細の表示から入力を開く"),
    ("open_at", "キーと詳細の表示から入力を開く"),
    ("mark_at", "ヘルプの選んだ行の印を描く"),
    ("clear_query_at", "リストの選択の状態を戻す"),
    ("body_at", "リストの選択の描く行の添字"),
    (
        "open_settings_at",
        "設定の画面を区画で開く(押せる所は view_button_at)",
    ),
    (
        "hint_at",
        "窓の下の縁の当たりの共通の計算(押せる所は各窓の *_click)",
    ),
    ("slot_at", "画面の行から表の行への計算"),
    ("ghost_at", "添えた薄い行の計算(描くのにも使う)"),
    ("detail_input_at", "詳細の表示の入力の欄の置き場"),
    ("sort_button_at", "試験だけの関数"),
];

/// ソース(試験のファイルを除く)から拾った、マウスの関数の形の名前。
fn mouse_fns(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let Some(at) = line.find("fn ") else { continue };
        if line[..at].contains("//") {
            continue;
        }
        let name: String = line[at + 3..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        let mouse = name == "click"
            || name.ends_with("_click")
            || name.ends_with("_at")
            || name.contains("wheel")
            || name == "drag"
            || name.starts_with("drag_");
        if mouse {
            out.insert(name);
        }
    }
    out
}

fn sources() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut text = String::new();
    for dir in [root.clone(), root.join("ui")] {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if p.extension().is_some_and(|x| x == "rs") && !name.starts_with("test_") {
                text.push_str(&mdgrid::textfile::read_text(&p).unwrap());
                text.push('\n');
            }
        }
    }
    text
}

/// 表にもマウスでないものの一覧にも無い、マウスの関数。
fn unlisted(text: &str) -> Vec<String> {
    mouse_fns(text)
        .into_iter()
        .filter(|f| !PLACES.iter().any(|(p, ..)| p == f) && !NOT_PLACES.iter().any(|(n, _)| n == f))
        .collect()
}

#[test]
fn test_every_mouse_place_has_a_default_key() {
    // [utest -> req~keyboard.mouse-has-key~1] マウスで押せる所ごとの、同じ結果になる動作の一覧の全部の行で、どの動作にも
    // その画面のモードの既定のキーがある。
    let mut missing = Vec::new();
    for (f, place, mode, actions) in PLACES {
        assert!(!actions.is_empty(), "{f} の {place} に動作が無い");
        for a in *actions {
            if key_for(BINDINGS, *mode, *a).is_none() {
                missing.push(format!("{f}: {place}({} の {})", mode.name(), a.name()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "既定のキーの無い動作:\n{}",
        missing.join("\n")
    );
    // 行の関数は、どれもソースにある(消した関数の行を残さない)。
    let text = sources();
    for (f, ..) in PLACES {
        assert!(text.contains(&format!("fn {f}(")), "{f} がソースに無い");
    }
}

#[test]
fn test_every_mouse_function_is_listed() {
    // [utest -> req~keyboard.mouse-has-key~1] ソースのマウスの関数は、どれも一覧に行がある(か、マウスでない理由がある)。
    let text = sources();
    // 拾えていることの確かめ(マウスの関数は 40 より多い)。
    assert!(mouse_fns(&text).len() > 40, "{:?}", mouse_fns(&text));
    let missed = unlisted(&text);
    assert!(
        missed.is_empty(),
        "一覧に行の無いマウスの関数(押せる所と同じ結果のキーの動作を PLACES に足す):\n{}",
        missed.join("\n")
    );
}

#[test]
fn test_new_mouse_place_without_a_row_fails() {
    // [utest -> req~keyboard.mouse-has-key~1] マウスで押せる所を新しく足し(`badge_click`)、一覧に行を足さなければ落ちる。
    let text = "impl App {\n    pub(crate) fn badge_click(&mut self, x: u16, y: u16) {}\n}\n";
    assert_eq!(unlisted(text), ["badge_click"]);
}
