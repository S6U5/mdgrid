//! 木の画面(TR-1〜TR-7)。値は作ったもの。

use super::app::{App, ColorMode};
use super::external::OpenLog;
use super::keymap::{Action, Mode};
use super::startup::Startup;
use super::test_screen::{ch, ctrl, press, read, text, Tmp};
use super::width::width;
use mdgrid::config::Config;
use mdgrid::source::markdown::Markdown;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::KeyCode;
use ratatui::Terminal;
use std::path::PathBuf;

/// TR-3 の例の行: `bar > 開発`(2行)・`bar > 開発 > Web`(1行)・`other`(1行)・空(1行)。
const NOTES: &[(&str, &str)] = &[
    (
        "alpha.md",
        "---\nfolder: bar > 開発\norder: 20\nurl: https://example.com/alpha\nstatus: active\n---\n",
    ),
    (
        "beta.md",
        "---\nfolder: bar > 開発\norder: 10\nurl: file:///etc/passwd\nstatus: active\n---\n",
    ),
    (
        "gamma.md",
        "---\nfolder: bar > 開発 > Web\norder: 1\nstatus: archived\n---\n",
    ),
    (
        "delta.md",
        "---\nfolder: other\norder: 5\nurl: javascript:alert(1)\nstatus: active\n---\n",
    ),
    ("eps.md", "---\nfolder: \"\"\nstatus: active\n---\n"),
];

const TREE: &str = "tree = { path = \"folder\", order = \"order\" }";

/// 印(根 = 一時フォルダ)の [[table]] に `tree_line` を書いて、`notes` を表として開く。
fn boot_with(tag: &str, notes: &[(&str, &str)], tree_line: &str) -> (Tmp, App) {
    let tmp = Tmp::new(tag);
    for (n, t) in notes {
        tmp.write(n, t);
    }
    std::fs::create_dir_all(tmp.0.join(".mdgrid")).unwrap();
    std::fs::write(
        tmp.0.join(".mdgrid/workspace.toml"),
        format!("[[table]]\nname = \"BM\"\npath = \"notes\"\n{tree_line}\n"),
    )
    .unwrap();
    let dir: PathBuf = tmp.notes();
    let src = Markdown::open(std::slice::from_ref(&dir)).unwrap();
    let mut app = App::new(Box::new(src), ColorMode::None);
    app.resize(120, 30);
    app.start(Startup {
        config: Config::default(),
        warnings: Vec::new(),
        readonly: false,
        no_color: false,
        state_dir: Some(tmp.0.join("state")),
        config_dir: Some(tmp.0.join("config")),
        target: dir,
        base: None,
    });
    while !app.loaded() {
        app.load_step(100);
    }
    (tmp, app)
}

fn boot(tag: &str) -> (Tmp, App) {
    boot_with(tag, NOTES, TREE)
}

/// App の大きさで描いた画面の文字。
fn screen(a: &App) -> String {
    let (w, h) = a.size;
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| super::draw(f, a)).unwrap();
    text(t.backend().buffer())
}

/// 画面の行と桁で、`what` の最初の字の位置。
fn find(s: &str, what: &str) -> Option<(u16, u16)> {
    s.lines()
        .enumerate()
        .find_map(|(y, l)| l.find(what).map(|i| (width(&l[..i]) as u16, y as u16)))
}

/// 行のノートの名前(拡張子なし)。
fn lab(a: &App, r: &mdgrid::source::RowId) -> String {
    a.src.label(r).trim_end_matches(".md").to_string()
}

/// 選んでいるフォルダの名前。
fn sel_folder(a: &App) -> String {
    let ft = a.folder_tree.as_ref().unwrap();
    ft.tree.folders[ft.sel].name.clone()
}

/// 右の欄に並ぶ行のノートの名前(順のまま)。
fn right_names(a: &App) -> Vec<String> {
    let ft = a.folder_tree.as_ref().unwrap();
    ft.tree.folders[ft.sel]
        .rows
        .iter()
        .map(|&i| lab(a, &ft.rows[i]))
        .collect()
}

/// フォルダの欄で ↓ を押して `name` のフォルダを選ぶ。
fn goto_folder(a: &mut App, name: &str) {
    for _ in 0..20 {
        if sel_folder(a) == name {
            return;
        }
        press(a, KeyCode::Down);
    }
    panic!("フォルダ {name} が選べない");
}

/// 表の画面で `name` の行を選ぶ。
fn table_row(a: &mut App, name: &str) {
    let at = a.rows.iter().position(|r| lab(a, r) == name).unwrap();
    a.row = a
        .slots
        .iter()
        .position(|s| *s == super::grid::Slot::Row(at))
        .unwrap();
}

#[test]
fn test_tr_1_menu_offers_tree_and_switches() {
    // [utest -> req~tree.screen-type~1, req~tree.screen-menu~2] 印に階層の列を書いた表で「▦ 表 ▾」を押す → 窓に「木」。選ぶ → 木の画面。
    let (_t, mut a) = boot("tr1menu");
    assert_eq!(a.message, None, "警告が無い");
    let s = screen(&a);
    let (x, y) = find(&s, "▦ 表 ▾").expect("ヘッダーのメニュー");
    a.click(x + 1, y);
    assert_eq!(a.mode, Mode::ScreenMenu);
    let s = screen(&a);
    let (x, y) = s
        .lines()
        .enumerate()
        .skip(y as usize + 1)
        .find_map(|(yy, l)| {
            l.find(" 木")
                .filter(|_| {
                    l.trim_end()
                        .trim_end_matches(['│', '|'])
                        .trim_end()
                        .ends_with('T')
                })
                .map(|i| (width(&l[..i]) as u16 + 1, yy as u16))
        })
        .unwrap_or_else(|| panic!("窓に「木」と切り替えのキー T:\n{s}"));
    a.click(x, y);
    assert_eq!(a.mode, Mode::Tree, "{:?}", a.message);
    let s = screen(&a);
    assert!(s.contains("▤ 木 ▾"), "{s}");
    // T で表に戻り、もう一度 T で木。
    ch(&mut a, 'T');
    assert_eq!(a.mode, Mode::Table);
    assert!(a.folder_tree.is_none());
    ch(&mut a, 'T');
    assert_eq!(a.mode, Mode::Tree);
    press(&mut a, KeyCode::Esc);
    assert_eq!(a.mode, Mode::Table);
}

#[test]
fn test_tr_1_no_tree_without_setting() {
    // [utest -> req~tree.screen-menu~2] 設定の無い表 → 窓に「木」が無く、T は理由を出して表のまま。
    let (_t, mut a) = boot_with("tr1none", NOTES, "");
    a.apply(Action::Escape);
    a.open_screen_menu();
    assert_eq!(a.mode, Mode::ScreenMenu);
    let s = screen(&a);
    assert!(!s.contains('木'), "{s}");
    a.close_screen_menu();
    ch(&mut a, 'T');
    assert_eq!(a.mode, Mode::Table);
    assert!(
        a.message.as_deref().unwrap_or("").contains("tree"),
        "{:?}",
        a.message
    );
}

#[test]
fn test_tr_1_tree_uses_view_rows() {
    // [utest -> req~tree.screen-view-rows~1] 今の表のビューを通った行だけ: status が active の行だけのビュー → archived の行(gamma)は木に出ない。
    let tmp = Tmp::new("tr1view");
    for (n, t) in NOTES {
        tmp.write(n, t);
    }
    let base = tmp.notes().join("bm.base");
    std::fs::write(
        &base,
        "views:\n  - type: table\n    name: 使う\n    filters:\n      and:\n        - status == \"active\"\n    order:\n      - folder\n      - order\n      - url\n",
    )
    .unwrap();
    std::fs::create_dir_all(tmp.0.join(".mdgrid")).unwrap();
    std::fs::write(
        tmp.0.join(".mdgrid/workspace.toml"),
        format!("[[table]]\nname = \"BM\"\npath = \"notes/bm.base\"\n{TREE}\n"),
    )
    .unwrap();
    let t = crate::open_target(std::slice::from_ref(&base), None).unwrap();
    let mut a = App::new(Box::new(t.src), ColorMode::None);
    a.resize(120, 30);
    a.start(Startup {
        config: Config::default(),
        warnings: Vec::new(),
        readonly: false,
        no_color: false,
        state_dir: Some(tmp.0.join("state")),
        config_dir: Some(tmp.0.join("config")),
        target: base.clone(),
        base: t.base,
    });
    while !a.loaded() {
        a.load_step(100);
    }
    ch(&mut a, 'T');
    assert_eq!(a.mode, Mode::Tree, "{:?}", a.message);
    let ft = a.folder_tree.as_ref().unwrap();
    let names: Vec<String> = ft.rows.iter().map(|r| lab(&a, r)).collect();
    assert!(!names.iter().any(|n| n == "gamma"), "{names:?}");
    assert!(names.iter().any(|n| n == "alpha"), "{names:?}");
    // Web のフォルダも出ない(行が無い)。
    assert!(!screen(&a).contains("Web"), "{}", screen(&a));
}

#[test]
fn test_tr_2_empty_separator_warns_and_no_tree() {
    // [utest -> req~tree.config-invalid~2] separator = "" → 警告1行で、メニューに「木」が出ない。
    let (_t, mut a) = boot_with(
        "tr2sep",
        NOTES,
        "tree = { path = \"folder\", separator = \"\" }",
    );
    let m = a.message.clone().unwrap_or_default();
    assert!(
        m.contains(".mdgrid/workspace.toml: table[1].tree.separator: "),
        "{m}"
    );
    assert!(!a.tree_ready());
    ch(&mut a, 'T');
    assert_eq!(a.mode, Mode::Table);
}

#[test]
fn test_tr_2_missing_column_warns_and_no_tree() {
    // [utest -> req~tree.config-invalid~2] path の列が表に無い → 読み終えたときに CLI-3 の形の警告で、木を出さない。
    let (_t, mut a) = boot_with("tr2col", NOTES, "tree = { path = \"place\" }");
    let m = a.message.clone().unwrap_or_default();
    assert!(
        m.contains(".mdgrid/workspace.toml: table[1].tree.path: ") && m.contains("place"),
        "{m}"
    );
    assert!(!a.tree_ready());
    ch(&mut a, 'T');
    assert_eq!(a.mode, Mode::Table);
}

#[test]
fn test_tr_2_custom_separator() {
    // [utest -> req~tree.config-path~1] separator を書けばその区切りで切る。
    let notes: &[(&str, &str)] = &[
        ("a.md", "---\nfolder: x/y\n---\n"),
        ("b.md", "---\nfolder: x\n---\n"),
    ];
    let (_t, mut a) = boot_with(
        "tr2custom",
        notes,
        "tree = { path = \"folder\", separator = \"/\" }",
    );
    ch(&mut a, 'T');
    let ft = a.folder_tree.as_ref().unwrap();
    let names: Vec<(String, usize)> = ft
        .shown()
        .into_iter()
        .map(|f| (ft.tree.folders[f].name.clone(), ft.tree.folders[f].count))
        .collect();
    assert_eq!(names, vec![("x".into(), 2), ("y".into(), 1)]);
}

#[test]
fn test_tr_3_tree_counts_fold_and_none() {
    // [utest -> req~tree.folders-count~1, req~tree.folders-toggle~2] 左の木: bar(3)・開発(3)・Web(1)・other(1)・(なし)(1)。開発を閉じる → Web が隠れ、数は3のまま。
    let (_t, mut a) = boot("tr3");
    ch(&mut a, 'T');
    let s = screen(&a);
    let line = |s: &str, name: &str| -> String {
        s.lines()
            .find(|l| l.contains(name))
            .unwrap_or_else(|| panic!("{name}:\n{s}"))
            .to_string()
    };
    for (name, n) in [
        ("▾ bar", "3"),
        ("▾ 開発", "3"),
        ("Web", "1"),
        ("other", "1"),
        ("(なし)", "1"),
    ] {
        let l = line(&s, name);
        let after = &l[l.find(name).unwrap() + name.len()..];
        let first: String = after
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        assert_eq!(first, n, "{name}: {l}");
    }
    // 並び: bar → 開発 → Web → other → (なし)。
    let ys: Vec<u16> = ["▾ bar", "▾ 開発", "Web", "other", "(なし)"]
        .iter()
        .map(|n| find(&s, n).unwrap().1)
        .collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}\n{s}");
    goto_folder(&mut a, "開発");
    press(&mut a, KeyCode::Left);
    let s = screen(&a);
    assert!(!s.contains("Web"), "{s}");
    let l = line(&s, "▸ 開発");
    assert!(l.contains(" 3"), "{l}");
    press(&mut a, KeyCode::Char(' '));
    assert!(screen(&a).contains("Web"));
}

#[test]
fn test_tr_4_rows_by_order_and_enter_jumps() {
    // [utest -> req~tree.rows-direct~1, req~tree.rows-order~1] 開発 を選ぶ → order の小さい順(数でない・空は後ろ)。行で Enter → 表の画面でその行。
    let mut notes = NOTES.to_vec();
    notes.push(("zeta.md", "---\nfolder: bar > 開発\norder: abc\n---\n"));
    notes.push(("omega.md", "---\nfolder: bar > 開発\n---\n"));
    let (_t, mut a) = boot_with("tr4", &notes, TREE);
    ch(&mut a, 'T');
    goto_folder(&mut a, "開発");
    assert_eq!(right_names(&a), vec!["beta", "alpha", "omega", "zeta"]);
    let s = screen(&a);
    // 右の欄の名前は表のノートの欄と同じ見せ方(`.md` なし。screen.note-name-everywhere)。
    let ys: Vec<u16> = ["beta", "alpha", "omega", "zeta"]
        .iter()
        .map(|n| find(&s, n).unwrap_or_else(|| panic!("{n}:\n{s}")).1)
        .collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}\n{s}");
    // 今のビューの列(folder・order など)も出る。
    assert!(
        s.lines().any(|l| l.contains("beta") && l.contains("10")),
        "{s}"
    );
    // 右の欄へ移って2行目(alpha)で Enter。
    press(&mut a, KeyCode::Tab);
    press(&mut a, KeyCode::Up);
    press(&mut a, KeyCode::Up);
    press(&mut a, KeyCode::Down);
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Table);
    let cur = a.cur_row().unwrap();
    assert_eq!(lab(&a, &cur), "alpha");
}

#[test]
fn test_tr_4_opens_at_current_row() {
    // [utest -> req~tree.rows-direct~1] 表で選んでいる行があれば、木はそのフォルダとその行を選んで開く。
    let (_t, mut a) = boot("tr4cur");
    table_row(&mut a, "gamma");
    ch(&mut a, 'T');
    assert_eq!(sel_folder(&a), "Web");
    assert_eq!(right_names(&a), vec!["gamma"]);
}

#[test]
fn test_tr_5_open_url_shows_and_passes_value() {
    // [utest -> req~tree.open-url-action~1, req~tree.open-url-scheme~1] url が https の行で「URL を開く」→ 帯に URL、開く口に渡る。file・javascript の行は開かない。
    let (_t, mut a) = boot("tr5");
    let log = OpenLog::default();
    let seen = log.0.clone();
    a.opener = Box::new(log);
    table_row(&mut a, "alpha");
    ch(&mut a, 'T');
    a.folder_tree.as_mut().unwrap().focus = super::folder_tree::Pane::Rows;
    // 操作の一覧(x)に「URL を開く」がある。
    ch(&mut a, 'x');
    let s = screen(&a);
    assert!(in_menu(&s, "URL を開く"), "{s}");
    press(&mut a, KeyCode::Enter);
    assert_eq!(
        *seen.borrow(),
        vec!["https://example.com/alpha".to_string()]
    );
    let m = a.message.clone().unwrap_or_default();
    assert!(m.contains("https://example.com/alpha"), "{m}");
    assert!(screen(&a).contains("https://example.com/alpha"));
    // file:/// の行(beta)は開かない: 一覧に出ず、o は理由を出す。
    press(&mut a, KeyCode::Up);
    assert_eq!(
        lab(&a, a.folder_tree.as_ref().unwrap().row().unwrap()),
        "beta"
    );
    ch(&mut a, 'x');
    assert!(in_menu(&screen(&a), "表でこの行を見る"), "{}", screen(&a));
    assert!(!in_menu(&screen(&a), "URL を開く"), "{}", screen(&a));
    press(&mut a, KeyCode::Esc);
    ch(&mut a, 'o');
    assert_eq!(seen.borrow().len(), 1);
    assert!(a.message.is_some());
    // javascript: の行(delta)も開かない。
    goto_folder_any(&mut a, "other");
    ch(&mut a, 'o');
    assert_eq!(seen.borrow().len(), 1);
    // パレットの open_url(木から開いて木に戻る)。
    goto_folder_any(&mut a, "開発");
    a.folder_tree.as_mut().unwrap().focus = super::folder_tree::Pane::Rows;
    a.folder_tree.as_mut().unwrap().item = 1;
    ch(&mut a, ':');
    for c in "open_url".chars() {
        ch(&mut a, c);
    }
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Tree);
    assert_eq!(seen.borrow().len(), 2);
    // 表の画面の操作の一覧(SR-24)の行の節にも出る。
    press(&mut a, KeyCode::Esc);
    table_row(&mut a, "alpha");
    let items: Vec<Action> = super::menu::items(&a)
        .into_iter()
        .map(|i| i.action)
        .collect();
    assert!(items.contains(&Action::OpenUrl), "{items:?}");
    table_row(&mut a, "beta");
    let items: Vec<Action> = super::menu::items(&a)
        .into_iter()
        .map(|i| i.action)
        .collect();
    assert!(!items.contains(&Action::OpenUrl), "{items:?}");
}

/// 行の操作の窓に `label` の項目があるか(窓の縁の縦の線の内側の「> 」か「  」の後ろ)。
fn in_menu(s: &str, label: &str) -> bool {
    s.lines()
        .any(|l| l.contains(&format!("│> {label}")) || l.contains(&format!("│  {label}")))
}

/// フォルダの欄に移って `name` を選ぶ。
fn goto_folder_any(a: &mut App, name: &str) {
    a.folder_tree.as_mut().unwrap().focus = super::folder_tree::Pane::Folders;
    for _ in 0..20 {
        press(a, KeyCode::Up);
    }
    goto_folder(a, name);
}

#[test]
fn test_tr_6_layout_by_width() {
    // [utest -> req~tree.layout-width~1, req~tree.layout-legible~1] 幅 160・100 は並べ、60 は1つずつ(タブと Tab で切り替え)。どの幅でも行は幅に収まる。
    let (_t, mut a) = boot("tr6");
    ch(&mut a, 'T');
    goto_folder(&mut a, "開発");
    for w in [160u16, 100] {
        a.resize(w, 30);
        let s = screen(&a);
        let both = s
            .lines()
            .any(|l| l.contains("フォルダ") && l.contains("行: bar > 開発"));
        assert!(both, "幅 {w} で並べる:\n{s}");
        fits(&a, w);
    }
    a.resize(60, 30);
    let s = screen(&a);
    assert!(s.contains("フォルダ"), "{s}");
    assert!(!s.contains("alpha"), "1つずつ(フォルダの欄だけ):\n{s}");
    fits(&a, 60);
    press(&mut a, KeyCode::Tab);
    let s = screen(&a);
    assert!(s.contains("alpha") && s.contains("行: bar > 開発"), "{s}");
    assert!(!s.contains("other"), "行の欄だけ:\n{s}");
    fits(&a, 60);
}

/// 描いた行が幅 `w - 1` に収まり、ちょうど埋まる(重ならない)。
fn fits(a: &App, w: u16) {
    for l in super::view::render(a, (w - 1) as usize, (a.size.1 - 1) as usize) {
        let lw: usize = l.spans.iter().map(|s| width(&s.content)).sum();
        assert!(lw <= (w - 1) as usize, "幅 {w} で {lw}: {l:?}");
    }
}

#[test]
fn test_tr_7_mouse() {
    // [utest -> req~tree.mouse-toggle~2, req~tree.mouse-row-reclick~2, req~tree.mouse-wheel~2] 開発 の印のクリック → 閉じる。Web をクリック → 選ぶ。右の行のクリック2回 → 表のその行へ。ホイールで上下。
    let (_t, mut a) = boot("tr7");
    ch(&mut a, 'T');
    let s = screen(&a);
    let (x, y) = find(&s, "▾ 開発").unwrap();
    a.click(x, y);
    assert!(!screen(&a).contains("Web"), "閉じる:\n{}", screen(&a));
    let s = screen(&a);
    let (x, y) = find(&s, "▸ 開発").unwrap();
    a.click(x, y);
    let s = screen(&a);
    let (x, y) = find(&s, "Web").unwrap_or_else(|| panic!("開く:\n{s}"));
    a.click(x + 1, y);
    assert_eq!(sel_folder(&a), "Web");
    // ホイールで上下にフォルダを選ぶ。
    a.wheel(false);
    assert_eq!(sel_folder(&a), "開発");
    a.wheel(true);
    assert_eq!(sel_folder(&a), "Web");
    a.wheel(false);
    // 右の行(alpha)のクリック: 1回目は選ぶ、2回目で表のその行へ。
    let s = screen(&a);
    let (x, y) = s
        .lines()
        .enumerate()
        .find_map(|(yy, l)| l.rfind("alpha").map(|i| (width(&l[..i]) as u16, yy as u16)))
        .unwrap();
    a.click(x + 1, y);
    assert_eq!(a.mode, Mode::Tree);
    assert_eq!(
        lab(&a, a.folder_tree.as_ref().unwrap().row().unwrap()),
        "alpha"
    );
    a.click(x + 1, y);
    assert_eq!(a.mode, Mode::Table);
    assert_eq!(lab(&a, &a.cur_row().unwrap()), "alpha");
}

#[test]
fn test_tr_5_open_url_refuses_disguised() {
    // [utest -> req~tree.open-url-disguised~1] 最後の部分が実行ファイルの拡張子で終わる URL(`%` を戻して読む)と、向きを変える文字を含む URL は開かずに理由を出す。
    // 最後の部分でない所(問い合わせ・途中の道)に拡張子やドメインがあるだけの URL は開く(誤って止めない)。
    let (_t, mut a) = super::test_screen::make(
        "tr5dis",
        &[
            (
                "a.md",
                "---\nurl: https://example.com/files/report.pdf.exe\n---\n",
            ),
            (
                "b.md",
                "---\nurl: https://example.com/setup%2Eexe?x=1\n---\n",
            ),
            ("c.md", "---\nurl: \"https://exa\u{202E}mple.com/\"\n---\n"),
            // ブラウザは `\` を `/` と読む(道の区切りを隠して点検を抜ける形)。
            ("c2.md", "---\nurl: 'https://example.com\\setup.exe'\n---\n"),
            // 道の無い、ホストだけの URL は止めない(`.run` は実在のトップレベルドメイン)。
            ("g.md", "---\nurl: https://example.run\n---\n"),
            ("d.md", "---\nurl: https://example.com/manual.pdf\n---\n"),
            (
                "e.md",
                "---\nurl: https://example.com/download?file=setup.exe\n---\n",
            ),
            (
                "f.md",
                "---\nurl: https://web.archive.org/web/2026/https://example.com\n---\n",
            ),
        ],
    );
    let log = OpenLog::default();
    let seen = log.0.clone();
    a.opener = Box::new(log);
    let at = |a: &App, n: &str| a.rows.iter().position(|r| a.src.label(r) == n).unwrap();
    for (name, word) in [
        ("a.md", "(.exe)"),
        ("b.md", "(.exe)"),
        ("c.md", "向き"),
        ("c2.md", "(.exe)"),
    ] {
        a.row = at(&a, name);
        a.open_url_here();
        let m = a.message.clone().unwrap_or_default();
        assert!(m.contains(word), "{name}: {m}");
        assert!(m.contains("開かない"), "{name}: {m}");
        assert!(!m.contains('\u{202E}'), "{name}: {m}");
    }
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
    for name in ["d.md", "e.md", "f.md", "g.md"] {
        a.row = at(&a, name);
        a.open_url_here();
    }
    assert_eq!(
        *seen.borrow(),
        vec![
            "https://example.com/manual.pdf".to_string(),
            "https://example.com/download?file=setup.exe".to_string(),
            "https://web.archive.org/web/2026/https://example.com".to_string(),
            "https://example.run".to_string(),
        ]
    );
}

// ---- 行を別のフォルダへ移す・並べ替える(tree.move-row-*・tree.reorder-*) ----

/// フォルダの欄で ↑ を押して `name` のフォルダを選ぶ。
fn goto_folder_up(a: &mut App, name: &str) {
    for _ in 0..20 {
        if sel_folder(a) == name {
            return;
        }
        press(a, KeyCode::Up);
    }
    panic!("フォルダ {name} が選べない");
}

/// 右の欄で選んでいる行のノートの名前。
fn sel_row(a: &App) -> String {
    let ft = a.folder_tree.as_ref().unwrap();
    lab(a, ft.row().unwrap())
}

/// 木の画面を開いて、フォルダ `folder` の右の欄の行 `row` を選ぶ。
fn open_at(a: &mut App, folder: &str, row: &str) {
    ch(a, 'T');
    assert_eq!(a.mode, Mode::Tree, "{:?}", a.message);
    a.folder_tree.as_mut().unwrap().focus = super::folder_tree::Pane::Folders;
    goto_folder(a, folder);
    press(a, KeyCode::Tab);
    for _ in 0..10 {
        if sel_row(a) == row {
            return;
        }
        press(a, KeyCode::Down);
    }
    panic!("行 {row} が選べない");
}

#[test]
fn test_tree_move_row_to_picked_folder() {
    // [utest -> req~tree.move-row-pick~1] folder が other の行(delta)で m → 左で Web を選んで Enter → delta が Web の行として出て、選んだまま。
    // [utest -> req~tree.move-row-pending~1] その行の folder を `bar > 開発 > Web` に書き換える変更が1つたまり、ノートはまだ書かない。
    let (t, mut a) = boot("trmove");
    open_at(&mut a, "other", "delta");
    ch(&mut a, 'm');
    assert_eq!(a.mode, Mode::Tree);
    let s = screen(&a);
    assert!(
        s.contains("移す先: delta"),
        "左の欄の題で移す行を示す:\n{s}"
    );
    assert!(
        a.message.as_deref().unwrap_or("").contains("Enter"),
        "移す先を選ぶ案内: {:?}",
        a.message
    );
    goto_folder_up(&mut a, "Web");
    // 移す先を選んでいる間も案内を出し直す。
    assert!(
        a.message.as_deref().unwrap_or("").contains("delta"),
        "{:?}",
        a.message
    );
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Tree, "{:?}", a.message);
    assert_eq!(sel_folder(&a), "Web", "{:?}", a.message);
    let names = right_names(&a);
    assert!(names.contains(&"delta".to_string()), "{names:?}");
    assert!(names.contains(&"gamma".to_string()), "{names:?}");
    assert_eq!(sel_row(&a), "delta");
    assert_eq!(a.changes.count(), 1);
    assert_eq!(
        a.plain(
            &a.rows[a.rows.iter().position(|r| lab(&a, r) == "delta").unwrap()],
            "folder"
        ),
        "bar > 開発 > Web"
    );
    assert_eq!(read(&t, "delta.md"), NOTES[3].1, "ノートはまだ書かない");
    // other は行が無くなって消え、Web の数は 2、bar は 4。
    let s = screen(&a);
    assert!(!s.contains("other"), "{s}");
    assert!(
        a.message
            .as_deref()
            .unwrap_or("")
            .contains("bar > 開発 > Web"),
        "{:?}",
        a.message
    );
}

#[test]
fn test_tree_move_row_save_shows_diff_then_writes() {
    // [utest -> req~tree.move-row-pending~1] 移したあと Ctrl+s → 表に戻って保存の確かめ(差分)。確定で folder を書く。u で取り消せる。
    let (t, mut a) = boot("trmovesave");
    open_at(&mut a, "other", "delta");
    ch(&mut a, 'm');
    goto_folder_up(&mut a, "Web");
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.changes.count(), 1);
    // 取り消しとやり直し(木の画面のまま)。
    ch(&mut a, 'u');
    assert_eq!(a.mode, Mode::Tree);
    assert_eq!(a.changes.count(), 0);
    ch(&mut a, 'U');
    assert_eq!(a.changes.count(), 1);
    ctrl(&mut a, 's');
    assert_eq!(a.mode, Mode::Confirm, "{:?}", a.message);
    let s = screen(&a);
    assert!(s.contains("-folder: other"), "{s}");
    assert!(s.contains("+folder: bar > 開発 > Web"), "{s}");
    assert_eq!(read(&t, "delta.md"), NOTES[3].1, "確定までは書かない");
    press(&mut a, KeyCode::Enter);
    assert!(
        read(&t, "delta.md").contains("folder: bar > 開発 > Web\n"),
        "{}",
        read(&t, "delta.md")
    );
    assert_eq!(a.changes.count(), 0);
}

#[test]
fn test_tree_move_row_cancel_same_and_none() {
    // [utest -> req~tree.move-row-pick~1] Esc で移すのをやめる(木の画面のまま、変更なし)。同じフォルダと (なし) へは移さず理由を出す(tbd~tree.move-to-none)。
    let (_t, mut a) = boot("trmovecancel");
    open_at(&mut a, "開発", "alpha");
    ch(&mut a, 'm');
    press(&mut a, KeyCode::Esc);
    assert_eq!(a.mode, Mode::Tree, "Esc は木を閉じずに移すのをやめる");
    assert!(a.folder_tree.as_ref().unwrap().moving.is_none());
    assert_eq!(a.changes.count(), 0);
    assert!(!screen(&a).contains("移す先"));
    // 同じフォルダ。
    press(&mut a, KeyCode::Tab);
    ch(&mut a, 'm');
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.changes.count(), 0);
    assert!(
        a.message.as_deref().unwrap_or("").contains("同じフォルダ"),
        "{:?}",
        a.message
    );
    // (なし)。
    press(&mut a, KeyCode::Tab);
    ch(&mut a, 'm');
    goto_folder(&mut a, "(なし)");
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.changes.count(), 0);
    assert!(
        a.message.as_deref().unwrap_or("").contains("(なし)"),
        "{:?}",
        a.message
    );
}

/// 並べ替えの例: フォルダ x の直下に a(10)・b(20)・c(30)。
const ORDERED: &[(&str, &str)] = &[
    ("a.md", "---\nfolder: x\norder: 10\n---\n"),
    ("b.md", "---\nfolder: x\norder: 20\n---\n"),
    ("c.md", "---\nfolder: x\norder: 30\n---\n"),
];

#[test]
fn test_tree_reorder_moves_and_renumbers() {
    // [utest -> req~tree.reorder-move~1] x の右で3行目(c)を K で上へ → 2行目(b)と入れ替わって a・c・b。
    // [utest -> req~tree.reorder-renumber~1] もう一度 K で c・a・b。order を 10・20・30 に振り直す変更がたまり、保存では差分を見せてから書く。
    let (t, mut a) = boot_with("trreorder", ORDERED, TREE);
    open_at(&mut a, "x", "c");
    ch(&mut a, 'K');
    assert_eq!(right_names(&a), ["a", "c", "b"], "{:?}", a.message);
    assert_eq!(sel_row(&a), "c", "動かした行を選んだまま");
    ch(&mut a, 'K');
    assert_eq!(right_names(&a), ["c", "a", "b"], "{:?}", a.message);
    let order_of = |a: &App, n: &str| {
        let r = a.rows.iter().find(|r| lab(a, r) == n).unwrap().clone();
        a.plain(&r, "order")
    };
    assert_eq!(["c", "a", "b"].map(|n| order_of(&a, n)), ["10", "20", "30"]);
    assert_eq!(read(&t, "c.md"), ORDERED[2].1, "ノートはまだ書かない");
    // 一番上でもう一度 K は動かさず理由を出す。
    ch(&mut a, 'K');
    assert_eq!(right_names(&a), ["c", "a", "b"]);
    assert!(a.message.is_some());
    ctrl(&mut a, 's');
    assert_eq!(a.mode, Mode::Confirm, "{:?}", a.message);
    let s = screen(&a);
    assert!(s.contains("-order: 30") && s.contains("+order: 10"), "{s}");
    press(&mut a, KeyCode::Enter);
    assert_eq!(read(&t, "c.md"), "---\nfolder: x\norder: 10\n---\n");
    assert_eq!(read(&t, "a.md"), "---\nfolder: x\norder: 20\n---\n");
    assert_eq!(read(&t, "b.md"), "---\nfolder: x\norder: 30\n---\n");
}

#[test]
fn test_tree_reorder_undo_and_down() {
    // [utest -> req~tree.reorder-move~1] J で下へ動かし、u で1手ずつ戻る(木の画面のまま)。
    let (_t, mut a) = boot_with("trreorderundo", ORDERED, TREE);
    open_at(&mut a, "x", "a");
    ch(&mut a, 'J');
    assert_eq!(right_names(&a), ["b", "a", "c"], "{:?}", a.message);
    assert_eq!(sel_row(&a), "a");
    ch(&mut a, 'u');
    assert_eq!(a.mode, Mode::Tree);
    assert_eq!(right_names(&a), ["a", "b", "c"]);
    assert_eq!(a.changes.count(), 0);
}

#[test]
fn test_tree_reorder_needs_order_column() {
    // [utest -> req~tree.reorder-renumber~1] tree に order が無ければ並べ替えず、order の書き方を出す。
    let (_t, mut a) = boot_with("trreordernone", ORDERED, "tree = { path = \"folder\" }");
    open_at(&mut a, "x", "b");
    ch(&mut a, 'K');
    assert_eq!(a.changes.count(), 0);
    assert!(
        a.message.as_deref().unwrap_or("").contains("order"),
        "{:?}",
        a.message
    );
}
