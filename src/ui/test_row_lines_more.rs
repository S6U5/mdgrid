//! 伸ばした行(CV-8)の飾りと位置の残り: 列の区切りと一行おきの色を高さ全部に、札は1行、その場の操作の窓は
//! 行の1行目から、ビューごとの上書きが表に効く。
//! 記録: specs/_history/decidespec/_changes/2026-10-12-row-lines.md(照合の指摘3)。

use super::startup::Startup;
use super::test_screen::{text, Tmp};
use super::*;
use mdgrid::source::markdown::Markdown;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;

const LONG50: &str = "abcdefghijklmnopqrstABCDEFGHIJKLMNOPQRST0123456789";

fn boot(name: &str, notes: &[(&str, String)], extra: &str, color: ColorMode) -> (Tmp, App) {
    let tmp = Tmp::new(name);
    for (n, t) in notes {
        tmp.write(n, t);
    }
    let toml = format!("[display]\ntop_padding = 0\nbar_padding = 0\n{extra}");
    let (config, warnings) = mdgrid::config::parse(&toml).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let src = Markdown::open(&[tmp.notes()]).unwrap();
    let mut a = App::new(Box::new(src), color);
    a.resize(100, 30);
    a.start(Startup {
        config,
        warnings: Vec::new(),
        readonly: false,
        no_color: color == ColorMode::None,
        state_dir: Some(tmp.0.join("state")),
        config_dir: None,
        target: tmp.notes(),
        base: None,
    });
    while !a.loaded() {
        a.load_step(100);
    }
    a.widths.insert("desc".into(), 20);
    (tmp, a)
}

fn buf(a: &App) -> Buffer {
    let (w, h) = a.size;
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| draw(f, a)).unwrap();
    term.backend().buffer().clone()
}

fn lines(a: &App) -> Vec<String> {
    text(&buf(a)).lines().map(str::to_string).collect()
}

fn line_of(l: &[String], t: &str) -> usize {
    l.iter()
        .position(|x| x.contains(t))
        .unwrap_or_else(|| panic!("「{t}」が無い:\n{}", l.join("\n")))
}

fn notes() -> Vec<(&'static str, String)> {
    vec![
        ("a.md", "---\ndesc: one\nk: x\n---\n".to_string()),
        ("b.md", format!("---\ndesc: {LONG50}\nk: y\n---\n")),
        ("c.md", "---\ndesc: three\nk: z\n---\n".to_string()),
    ]
}

#[test]
fn test_cv_8_column_lines_cover_whole_row() {
    // [utest -> req~cell-view.row-lines-continuation~1, req~cell-view.row-lines-full-height~1] 列の区切り線は、伸ばした行の2行目・3行目にも1行目と同じ桁に引く。
    let (_t, a) = boot(
        "cv8m_cols",
        &notes(),
        "row_extra_lines = 2\ncolumn_lines = true\n",
        ColorMode::None,
    );
    let l = lines(&a);
    let y = line_of(&l, "abcdefghijklmnopqrst");
    let bars = |s: &str| {
        s.chars()
            .enumerate()
            .filter(|(_, c)| *c == '│')
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    assert!(!bars(&l[y]).is_empty(), "{}", l.join("\n"));
    for k in [1, 2] {
        assert_eq!(
            bars(&l[y + k]),
            bars(&l[y]),
            "{}行目:\n{}",
            k + 1,
            l.join("\n")
        );
    }
}

#[test]
fn test_cv_8_zebra_covers_whole_row() {
    // [utest -> req~cell-view.row-lines-full-height~1] 一行おきの色は、伸ばした行(2番目のノート。色の付く行)の高さ全部に付き、次の行には付かない。
    let (_t, a) = boot(
        "cv8m_zebra",
        &[
            notes(),
            vec![("d.md", "---\ndesc: four\n---\n".to_string())],
        ]
        .concat(),
        "row_extra_lines = 2\nzebra = true\n",
        ColorMode::Indexed,
    );
    // 選んでいる行の色と混ざらないよう、4番目のノートを選ぶ。
    let mut a = a;
    a.row = 3;
    let l = lines(&a);
    let y = line_of(&l, "abcdefghijklmnopqrst");
    let b = buf(&a);
    let bg = |y: usize| b[(60, y as u16)].bg;
    assert_ne!(bg(y), bg(y - 1), "2番目の行は色が付く");
    for k in [1, 2] {
        assert_eq!(bg(y + k), bg(y), "{}行目も同じ色", k + 1);
    }
    assert_eq!(bg(y + 3), bg(y - 1), "次の行(3番目)は色なし");
}

#[test]
fn test_cv_8_chips_stay_one_line() {
    // [utest -> req~cell-view.row-lines-single-parts~1] リストの値の札は折り返さない: 札の列が狭くても、ほかが短ければ行は1行のまま。
    let notes = vec![
        (
            "a.md",
            "---\ntags: [alpha, beta, gamma, delta, epsilon, zeta]\n---\n".to_string(),
        ),
        ("b.md", "---\ntags: [x]\n---\n".to_string()),
    ];
    let (_t, mut a) = boot(
        "cv8m_chips",
        &notes,
        "row_extra_lines = 2\n",
        ColorMode::Rgb,
    );
    a.widths.insert("tags".into(), 10);
    a.row = 1;
    let l = lines(&a);
    let y = l.iter().position(|x| x.starts_with(" a ")).unwrap();
    assert!(
        l[y + 1].starts_with(">b "),
        "札の行は1行:\n{}",
        l.join("\n")
    );
}

#[test]
fn test_cv_8_menu_window_from_first_line() {
    // [utest -> req~cell-view.row-lines-edit-first-line~1] その場の操作の窓(と候補の窓)の位置の基は、伸ばした行の1行目。
    let (_t, mut a) = boot(
        "cv8m_menu",
        &notes(),
        "row_extra_lines = 2\n",
        ColorMode::None,
    );
    let l = lines(&a);
    let y = line_of(&l, "abcdefghijklmnopqrst");
    a.row = 1;
    a.col = a.cols.iter().position(|c| c == "desc").unwrap();
    a.scroll_into_view();
    let (_, ay) = super::menu::anchor(&a).expect("選んだセルの位置");
    assert_eq!(ay, y);
    // 伸ばした行の下の行の基は、伸ばした分だけ下。
    a.row = 2;
    let (_, cy) = super::menu::anchor(&a).unwrap();
    assert_eq!(cy, y + 3);
}

#[test]
fn test_cv_8_view_override_applies() {
    // [utest -> req~cell-view.row-lines-view-override~1, req~screen.display-options-config~2, req~screen.display-options-per-view~1] 設定は 0 でも、ビューの設定の上書きが 2 なら、そのビューの行は伸びる。
    let (_t, mut a) = boot("cv8m_view", &notes(), "", ColorMode::None);
    let before = lines(&a);
    assert!(
        before.iter().any(|x| x.contains("abcdefghijklmnopqrs…")),
        "{}",
        before.join("\n")
    );
    a.settings.display.row_extra_lines = Some(2);
    let l = lines(&a);
    let y = line_of(&l, "abcdefghijklmnopqrst");
    assert!(
        l[y + 1].contains("ABCDEFGHIJKLMNOPQRST"),
        "{}",
        l.join("\n")
    );
}

/// ノートの欄の幅の上限(幅 100 の画面の3割 = 29)より長い名前のノート。`n` 字の名前(英数字)。
fn long_name(n: usize) -> String {
    "abcdefghijklmnopqrstuvwxyz0123456789"
        .chars()
        .cycle()
        .take(n)
        .collect()
}

/// 名前 `name` のノートの行から続く `k` 行の、ノートの欄(左の端から値の列の手前まで)の字をつないだもの。
fn name_shown(l: &[String], name: &str, k: usize) -> String {
    let y = line_of(l, &name[..20]);
    let end = l[y][..l[y].find("v1").expect("値の列")].chars().count();
    (y..y + k)
        .map(|i| {
            // 左の1桁は行の印(`>`)。
            let t: String = l[i].chars().skip(1).take(end - 1).collect();
            t.trim().to_string()
        })
        .collect()
}

#[test]
fn test_row_lines_note_name_wraps() {
    // [utest -> req~cell-view.row-lines-note-name~1] row_extra_lines = 2 で、欄の幅(29)より長い 70 字の名前は3行に折り返し、全部見える。
    let name = long_name(70);
    let notes = [
        (format!("{name}.md"), "---\nk: v1\n---\n".to_string()),
        ("b.md".to_string(), "---\nk: v2\n---\n".to_string()),
    ];
    let refs: Vec<(&str, String)> = notes.iter().map(|(n, t)| (n.as_str(), t.clone())).collect();
    let (_t, a) = boot(
        "rl_name_wrap",
        &refs,
        "row_extra_lines = 2\n",
        ColorMode::None,
    );
    let l = lines(&a);
    assert_eq!(name_shown(&l, &name, 3), name, "{}", l.join("\n"));
    // 次のノートは、伸ばした3行の下。
    let y = line_of(&l, &name[..20]);
    assert!(l[y + 3].contains("v2"), "{}", l.join("\n"));
}

#[test]
fn test_row_lines_note_name_ellipsis() {
    // [utest -> req~cell-view.row-lines-note-name~1] 3行に入りきらない 120 字の名前は、3行目の終わりが `…`。
    let name = long_name(120);
    let refs = vec![("x.md", String::new())];
    let tmp_name = format!("{name}.md");
    let mut notes: Vec<(&str, String)> = vec![(tmp_name.as_str(), "---\nk: v1\n---\n".to_string())];
    notes.extend(refs);
    let (_t, a) = boot(
        "rl_name_ell",
        &notes,
        "row_extra_lines = 2\n",
        ColorMode::None,
    );
    let l = lines(&a);
    let shown = name_shown(&l, &name, 3);
    assert!(shown.ends_with('…'), "{}", l.join("\n"));
    assert!(
        name.starts_with(shown.trim_end_matches('…')),
        "{}",
        l.join("\n")
    );
}

#[test]
fn test_row_lines_note_name_one_line_at_zero() {
    // [utest -> req~cell-view.row-lines-note-name~1] row_extra_lines = 0 では、長い名前は1行のままで終わりが `…`。
    let name = long_name(70);
    let tmp_name = format!("{name}.md");
    let notes: Vec<(&str, String)> = vec![
        (tmp_name.as_str(), "---\nk: v1\n---\n".to_string()),
        ("b.md", "---\nk: v2\n---\n".to_string()),
    ];
    let (_t, a) = boot("rl_name_zero", &notes, "", ColorMode::None);
    let l = lines(&a);
    assert!(name_shown(&l, &name, 1).ends_with('…'), "{}", l.join("\n"));
    let y = line_of(&l, &name[..20]);
    assert!(l[y + 1].contains("v2"), "{}", l.join("\n"));
}

/// 長い名前(70 字)と長い desc(50 字)のノートと、短い名前で長い desc のノート。
fn wrap_notes(name: &str) -> Vec<(String, String)> {
    vec![
        (
            format!("{name}.md"),
            format!("---\ndesc: {LONG50}\nk: v1\n---\n"),
        ),
        (
            "b.md".to_string(),
            format!("---\ndesc: {LONG50}\nk: v2\n---\n"),
        ),
        (
            "c.md".to_string(),
            "---\ndesc: tiny\nk: v3\n---\n".to_string(),
        ),
    ]
}

fn boot_wrap(dir: &str, name: &str, extra: &str) -> (Tmp, App) {
    let notes = wrap_notes(name);
    let refs: Vec<(&str, String)> = notes.iter().map(|(n, t)| (n.as_str(), t.clone())).collect();
    boot(dir, &refs, extra, ColorMode::None)
}

#[test]
fn test_row_wrap_only_note_name() {
    // [utest -> req~cell-view.row-lines-columns~1] row_wrap = ["file.name"]: 名前は折り返して全部見え、desc は1行のまま … で終わる。短い名前の行は1行の高さ。
    let name = long_name(70);
    let (_t, a) = boot_wrap(
        "rw_name",
        &name,
        "row_extra_lines = 2\nrow_wrap = [\"file.name\"]\n",
    );
    let l = lines(&a);
    let y = line_of(&l, &name[..20]);
    assert!(l[y].contains("abcdefghijklmnopqrs…"), "{}", l.join("\n"));
    assert!(!l[y + 1].contains("ABCDEFGHIJ"), "{}", l.join("\n"));
    assert!(l[y + 2].contains(&name[58..]), "{}", l.join("\n"));
    // 短い名前で長い desc の行(b)は1行: すぐ下が c。
    assert!(l[y + 3].contains("v2"), "{}", l.join("\n"));
    assert!(l[y + 4].contains("v3"), "{}", l.join("\n"));
}

#[test]
fn test_row_wrap_only_value_column() {
    // [utest -> req~cell-view.row-lines-columns~1] row_wrap = ["desc"]: desc は3行に折り返し、名前は1行のまま … で終わる。
    let name = long_name(70);
    let (_t, a) = boot_wrap(
        "rw_desc",
        &name,
        "row_extra_lines = 2\nrow_wrap = [\"desc\"]\n",
    );
    let l = lines(&a);
    let y = line_of(&l, &name[..20]);
    assert!(l[y].contains('…'), "{}", l.join("\n"));
    assert!(l[y].contains("abcdefghijklmnopqrst"), "{}", l.join("\n"));
    assert!(
        l[y + 1].contains("ABCDEFGHIJKLMNOPQRST"),
        "{}",
        l.join("\n")
    );
    assert!(l[y + 2].contains("0123456789"), "{}", l.join("\n"));
    assert!(!l[y + 1].contains(&name[29..40]), "{}", l.join("\n"));
}

#[test]
fn test_row_wrap_unset_wraps_all() {
    // [utest -> req~cell-view.row-lines-columns~1] row_wrap を書かない・空の並びでは、名前も値の列も折り返す。
    let name = long_name(70);
    for extra in [
        "row_extra_lines = 2\n",
        "row_extra_lines = 2\nrow_wrap = []\n",
    ] {
        let (_t, a) = boot_wrap("rw_all", &name, extra);
        let l = lines(&a);
        let y = line_of(&l, &name[..20]);
        assert!(l[y + 1].contains(&name[29..40]), "{}", l.join("\n"));
        assert!(
            l[y + 1].contains("ABCDEFGHIJKLMNOPQRST"),
            "{}",
            l.join("\n")
        );
    }
}
