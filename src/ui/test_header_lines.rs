//! 列の見出しの行だけの区切り線(設定 `display.header_lines`。screen.header-lines)の試験。
//!
//! 材料は3つのノート(title と status)。status でまとめて、まとまりの見出しの行と集計の行でも確かめる。

use super::test_screen::{app_of, screen, Tmp};
use super::*;
use mdgrid::config::parse;
use mdgrid::settings::{Dir, Group};

fn open(name: &str, config: &str) -> (Tmp, App) {
    let tmp = Tmp::new(name);
    for (n, t, s) in [
        ("a.md", "alpha", "todo"),
        ("b.md", "beta", "done"),
        ("c.md", "gamma", "todo"),
    ] {
        tmp.write(n, &format!("---\ntitle: {t}\nstatus: {s}\n---\n"));
    }
    let mut a = app_of(&tmp, ColorMode::None);
    a.configure(&parse(config).unwrap().0);
    a.settings.group = Group::By {
        col: "status".into(),
        dir: Dir::Asc,
        hide_empty: false,
    };
    a.refresh();
    (tmp, a)
}

/// 画面の行ごとの `│` の桁(字の幅で数える)。
fn bars(line: &str) -> Vec<usize> {
    let mut x = 0;
    let mut out = Vec::new();
    for c in line.chars() {
        if c == '│' {
            out.push(x);
        }
        x += super::width::width(&c.to_string());
    }
    out
}

/// 列の見出しの行と、その下の表の行。
fn head_and_rows(a: &App) -> (String, Vec<String>) {
    let s = screen(a);
    let dy = view::data_y(a);
    let lines: Vec<&str> = s.lines().collect();
    let rows = lines[dy..dy + a.data_height()]
        .iter()
        .map(|l| (*l).to_string())
        .collect();
    (lines[dy - 1].to_string(), rows)
}

#[test]
fn test_header_lines_only_on_heading_row() {
    // [utest -> req~screen.header-lines~1] header_lines = true: 列の見出しの行の列の間に `│` が1つずつ出て、ノートの行・まとまりの見出しの行には無い。
    let (_t, a) = open("hl1", "[display]\nheader_lines = true\n");
    let (head, rows) = head_and_rows(&a);
    let (lay, cols) = view::visible_layout(&a);
    // ノートの欄と最初の列の間、列と列の間。
    let mut want = vec![lay.data_x() - 1];
    let mut x = lay.data_x();
    for &(_, w) in &cols[..cols.len() - 1] {
        x += w + 1;
        want.push(x - 1);
    }
    assert_eq!(bars(&head), want, "{}", screen(&a));
    assert!(rows.iter().any(|l| l.contains("alpha")), "{rows:?}");
    assert!(rows.iter().any(|l| l.contains("▾ status")), "{rows:?}");
    for l in &rows {
        assert!(!l.contains('│'), "{l}\n{}", screen(&a));
    }
}

#[test]
fn test_header_lines_keep_column_positions() {
    // [utest -> req~screen.header-lines~1] 線は列の間の空白1桁に出るので、書かないときとどの列の始まる桁も同じ。
    let (_t, off) = open("hl2a", "");
    let (_t2, on) = open("hl2b", "[display]\nheader_lines = true\n");
    assert_eq!(view::visible_layout(&off).1, view::visible_layout(&on).1);
    let (head_off, rows_off) = head_and_rows(&off);
    let (head_on, rows_on) = head_and_rows(&on);
    assert!(!head_off.contains('│'), "{head_off}");
    assert_eq!(head_on.replace('│', " "), head_off);
    assert_eq!(rows_on, rows_off);
}

#[test]
fn test_header_lines_bar_is_the_drag_boundary() {
    // [utest -> req~screen.header-lines~1] 見出しの行の `│` を押して右へ3桁ドラッグすると、その左の列の幅が3桁広がる。
    let (_t, mut a) = open("hl3", "[display]\nheader_lines = true\n");
    let (head, _) = head_and_rows(&a);
    let hy = view::data_y(&a) as u16 - 1;
    // 2本目の線(最初の列と次の列の間)。
    let x = bars(&head)[1] as u16;
    let j = view::boundary_at(&a, x, hy).expect("線の桁が境界").col;
    let w0 = view::layout(&a).widths[j];
    a.click(x, hy);
    a.drag(x + 3);
    a.release();
    assert_eq!(view::layout(&a).widths[j], w0 + 3);
}

#[test]
fn test_header_lines_same_as_column_lines_when_both() {
    // [utest -> req~screen.header-lines~1] column_lines = true なら、header_lines が true でも false でも同じ画面(どの行にも `│`)。
    let (_t, only) = open("hl4a", "[display]\ncolumn_lines = true\n");
    let (_t2, both) = open(
        "hl4b",
        "[display]\ncolumn_lines = true\nheader_lines = true\n",
    );
    let (_t3, off) = open(
        "hl4c",
        "[display]\ncolumn_lines = true\nheader_lines = false\n",
    );
    assert_eq!(screen(&both), screen(&only));
    assert_eq!(screen(&off), screen(&only));
    let (_, rows) = head_and_rows(&only);
    assert!(
        rows.iter().any(|l| l.contains("alpha") && l.contains('│')),
        "{rows:?}"
    );
}
