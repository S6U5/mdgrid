//! 列の型 `recurrence`(specs/requirements/routine.md の routine.rule-type・routine.rule-type-table)の画面の試験: セルを
//! 直すあいだの次の3回の日と「読めない」、読めない値も Enter で書くこと、表のセルの薄い次の回の日と型の合わない印。
//! 今日は 2026-11-24(火)に固定する(`App::today`)。期待値は要求の受け入れの例から取る。本物の実行ファイルでの
//! 確かめは tests/test_recurrence_type_e2e.rs。

use super::keymap::Mode;
use super::test_chart::{boot, md, screen};
use super::test_screen::{col_named, press, typing};
use super::*;
use mdgrid::source::NewValue;
use mdgrid::types;
use ratatui::crossterm::event::KeyCode;

const TYPES: &str = "[types]\n\"繰り返し\" = \"recurrence\"\n";

/// 型が `recurrence` の列「繰り返し」(と型を書かない列 `recurrence`)の表。今日は 2026-11-24。
fn app(tag: &str, notes: &[(&str, &str)], top: &str) -> (super::test_screen::Tmp, App) {
    let (t, mut a) = boot(tag, &md(notes), top, "");
    a.today = types::parse_date("2026-11-24").unwrap();
    (t, a)
}

/// 名前が `label` の行の列 `col` のセルを開き、今の文字を消して `text` を打つ(確定はしない)。
fn type_into(a: &mut App, label: &str, col: &str, text: &str) {
    a.row = a
        .rows
        .iter()
        .position(|r| a.src.label(r).trim_end_matches(".md") == label)
        .unwrap_or_else(|| panic!("行 {label} が無い"));
    a.scroll_into_view();
    col_named(a, col);
    press(a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Edit);
    press(a, KeyCode::End);
    let n = a.input.as_ref().unwrap().text.chars().count();
    for _ in 0..n {
        press(a, KeyCode::Backspace);
    }
    typing(a, text);
}

/// 画面のうち、`needle` を含む行。
fn line_with(s: &str, needle: &str) -> String {
    s.lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle} の行が無い:\n{s}"))
        .to_string()
}

#[test]
fn test_rule_type_shows_the_next_three_dates_while_typing() {
    // [utest -> req~routine.rule-type~1] 型が `recurrence` の列のセルに `毎月 第2火曜` と打つと、欄の横に
    // 2026-12-08(火)・2027-01-12(火)・2027-02-09(火) が出る。
    let (_t, mut a) = app("rule-type-dates", &[("会議", "繰り返し: 毎週 月")], TYPES);
    type_into(&mut a, "会議", "繰り返し", "毎月 第2火曜");
    let s = screen(&a);
    let l = line_with(&s, "毎月 第2火曜");
    assert!(
        l.contains("2026-12-08(火)・2027-01-12(火)・2027-02-09(火)"),
        "{s}"
    );
}

#[test]
fn test_rule_type_unreadable_still_writes_on_enter() {
    // [utest -> req~routine.rule-type~1] `月の終わりごろ` と打つと欄の横に「読めない」が出て、Enter でそのまま
    // ためる変更になる(止めない)。
    let (_t, mut a) = app("rule-type-bad", &[("家計", "繰り返し: 毎月 末日")], TYPES);
    type_into(&mut a, "家計", "繰り返し", "月の終わりごろ");
    let s = screen(&a);
    assert!(line_with(&s, "月の終わりごろ").contains("読めない"), "{s}");
    press(&mut a, KeyCode::Enter);
    assert_ne!(a.mode, Mode::Edit);
    let row = a.rows[a.row].clone();
    assert_eq!(
        a.changes.pending(&row, "繰り返し"),
        Some(&NewValue::Str("月の終わりごろ".into()))
    );
}

#[test]
fn test_rule_type_untyped_column_shows_nothing() {
    // [utest -> req~routine.rule-type~1] 型を書いていない列 `recurrence` に `毎月 第2火曜` と打っても、欄の横に日も
    // 「読めない」も出ない(ふつうの文字の列)。
    let (_t, mut a) = app("rule-type-untyped", &[("会議", "recurrence: 毎週 月")], "");
    type_into(&mut a, "会議", "recurrence", "毎月 第2火曜");
    let s = screen(&a);
    let l = line_with(&s, "毎月 第2火曜");
    assert!(!l.contains("2026-12-08") && !l.contains("読めない"), "{s}");
}

#[test]
fn test_rule_type_every_forms_count_from_start() {
    // [utest -> req~routine.rule-type~1] `every` の仲間は同じ行の列 `start` から数える(`start: 2026-11-06` の
    // `every 2w fri` → 2026-12-04 から)。
    let (_t, mut a) = app(
        "rule-type-start",
        &[("支払い", "繰り返し: 毎月 1日\nstart: 2026-11-06")],
        TYPES,
    );
    type_into(&mut a, "支払い", "繰り返し", "every 2w fri");
    let s = screen(&a);
    assert!(
        line_with(&s, "every 2w fri").contains("2026-12-04(金)・2026-12-18(金)・2027-01-01(金)"),
        "{s}"
    );
}

#[test]
fn test_rule_type_table_adds_the_next_date_and_marks_bad_values() {
    // routine.rule-type-table(確かめは stest の tests/test_recurrence_type_e2e.rs): 表のセルは、読める値なら値と次の回の日(12/14(月))、読めない値なら
    // 型の合わない印 `!`。列は増えない。
    let notes = [
        ("会議", "繰り返し: 毎月 第2月曜"),
        ("家計", "繰り返し: 月の終わりごろ"),
    ];
    let (_t, a) = app("rule-type-table", &notes, TYPES);
    let (_u, plain) = app("rule-type-table-plain", &notes, "");
    assert_eq!(a.cols, plain.cols, "列の数は型を書かないときと同じ");
    let s = screen(&a);
    assert!(line_with(&s, "毎月 第2月曜").contains("12/14(月)"), "{s}");
    assert!(
        line_with(&s, "月の終わりごろ").contains("!月の終わりごろ"),
        "{s}"
    );
}
