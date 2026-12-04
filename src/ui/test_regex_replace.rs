//! 正規表現で置き換える(cell-edit.regex-replace・cell-edit.regex-replace-each・cell-edit.regex-replace-skip)。

use super::keymap::{Action, Mode};
use super::test_screen::{ch, col_named, make, press, typing};
use super::*;
use mdgrid::source::NewValue;
use ratatui::crossterm::event::KeyCode;

const NOTES: &[(&str, &str)] = &[
    ("a.md", "---\nstatus: v1\ntitle: 2025-会議\nn: 1\n---\n"),
    ("b.md", "---\nstatus: v1\ntitle: a-b-c\nn: 2\n---\n"),
    ("c.md", "---\nstatus: v1\ntitle: c\n---\n"),
];

fn go_row(a: &mut App, label: &str) {
    a.row = a
        .rows
        .iter()
        .position(|r| r.0.ends_with(&format!("{label}.md")))
        .unwrap_or_else(|| panic!("行 {label} が無い"));
    a.scroll_into_view();
}

fn at(a: &App, label: &str, col: &str) -> Option<NewValue> {
    let r = a
        .rows
        .iter()
        .find(|r| r.0.ends_with(&format!("{label}.md")))
        .unwrap();
    a.changes.pending(r, col).cloned()
}

/// 今の列で「正規表現で置き換える」を選び、正規表現と置き換える文字を打つ。
fn replace(a: &mut App, pattern: &str, to: &str) {
    a.apply(Action::RegexReplace);
    assert_eq!(a.mode, Mode::Palette, "{:?}", a.message);
    typing(a, pattern);
    press(a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Palette, "{:?}", a.message);
    typing(a, to);
    press(a, KeyCode::Enter);
}

#[test]
fn test_regex_replace_selected_rows_only() {
    // [utest -> req~cell-edit.regex-replace~2] a と b に印を付けて `v1` → `v2`: a と b だけ変わり、`u` 1回で両方戻る。
    let (_t, mut a) = make("rxsel", NOTES);
    col_named(&mut a, "status");
    go_row(&mut a, "a");
    ch(&mut a, ' ');
    go_row(&mut a, "b");
    ch(&mut a, ' ');
    replace(&mut a, "v1", "v2");
    assert_eq!(a.mode, Mode::Table);
    let v2 = Some(NewValue::Str("v2".into()));
    assert_eq!(at(&a, "a", "status"), v2);
    assert_eq!(at(&a, "b", "status"), v2);
    assert_eq!(at(&a, "c", "status"), None);
    let m = a.message.clone().unwrap();
    assert!(m.contains("2 行で置き換えた"), "{m}");
    ch(&mut a, 'u');
    assert_eq!(a.changes.count(), 0, "1手で戻る");
}

#[test]
fn test_regex_replace_groups() {
    // [utest -> req~cell-edit.regex-replace~2] 選んでいなければ今の行だけ。`$2 ($1)` は組の文字。
    let (_t, mut a) = make("rxgrp", NOTES);
    col_named(&mut a, "title");
    go_row(&mut a, "a");
    replace(&mut a, r"(\d+)-(.+)", "$2 ($1)");
    assert_eq!(
        at(&a, "a", "title"),
        Some(NewValue::Str("会議 (2025)".into()))
    );
    assert_eq!(at(&a, "b", "title"), None);
}

#[test]
fn test_regex_replace_all_matches() {
    // [utest -> req~cell-edit.regex-replace-each~1] 値の中の当たる所を全部置き換える。
    let (_t, mut a) = make("rxall", NOTES);
    col_named(&mut a, "title");
    go_row(&mut a, "b");
    replace(&mut a, "-", "/");
    assert_eq!(at(&a, "b", "title"), Some(NewValue::Str("a/b/c".into())));
}

#[test]
fn test_regex_replace_list_items() {
    // [utest -> req~cell-edit.regex-replace-each~1] リストは要素ごと。空になった要素は外す。
    let notes: &[(&str, &str)] = &[
        ("a.md", "---\ntags:\n  - old-x\n  - keep\n  - old-y\n---\n"),
        ("b.md", "---\ntags:\n  - tmp\n  - keep\n---\n"),
    ];
    let (_t, mut a) = make("rxlist", notes);
    col_named(&mut a, "tags");
    go_row(&mut a, "a");
    replace(&mut a, "^old-", "new-");
    assert_eq!(
        at(&a, "a", "tags"),
        Some(NewValue::List(vec![
            "new-x".into(),
            "keep".into(),
            "new-y".into()
        ]))
    );
    go_row(&mut a, "b");
    replace(&mut a, "^tmp$", "");
    assert_eq!(
        at(&a, "b", "tags"),
        Some(NewValue::List(vec!["keep".into()]))
    );
}

#[test]
fn test_regex_replace_bad_pattern_stays_open() {
    // [utest -> req~cell-edit.regex-replace-skip~1] 読めない正規表現は理由を出して、入力を開いたまま。
    let (_t, mut a) = make("rxbad", NOTES);
    col_named(&mut a, "status");
    a.apply(Action::RegexReplace);
    typing(&mut a, "(");
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Palette);
    let m = a.message.clone().unwrap();
    assert!(m.contains("正規表現が読めない"), "{m}");
    assert_eq!(a.changes.count(), 0);
}

#[test]
fn test_regex_replace_skips_type_mismatch() {
    // [utest -> req~cell-edit.regex-replace-skip~1] 数の列で数にならない結果は飛ばし、数と理由を出す。
    let (_t, mut a) = make("rxnum", NOTES);
    col_named(&mut a, "n");
    go_row(&mut a, "a");
    ch(&mut a, ' ');
    go_row(&mut a, "b");
    ch(&mut a, ' ');
    replace(&mut a, "1", "x");
    assert_eq!(a.changes.count(), 0);
    let m = a.message.clone().unwrap();
    assert!(
        m.contains("0 行で置き換えた") && m.contains("1行を飛ばした"),
        "{m}"
    );
}

#[test]
fn test_regex_replace_refuses_computed_and_readonly() {
    // [utest -> req~cell-edit.regex-replace-skip~1] 計算の列では入力を開かず理由。読むだけの起動ではパレットに出さない。
    let (_t, mut a) = make("rxcomp", NOTES);
    // 計算の列(ビューに出した `file.*` の列と同じ id)を選ぶ。
    a.cols.push("file.mtime".into());
    a.kinds.push(mdgrid::types::Kind::Text);
    col_named(&mut a, "file.mtime");
    a.apply(Action::RegexReplace);
    assert_eq!(a.mode, Mode::Table);
    let m = a.message.clone().unwrap();
    assert!(m.contains("計算の列は置き換えられない"), "{m}");
    a.readonly = true;
    col_named(&mut a, "status");
    a.apply(Action::RegexReplace);
    assert_eq!(a.mode, Mode::Table);
    // 書くコマンド(COMMANDS)は、読むだけの起動のパレットに出さない(help.rs の write_command)。
    assert!(super::keymap::COMMANDS
        .iter()
        .any(|c| c.action == Action::RegexReplace));
}
