//! 繰り返しの決まりの組み立ての窓(routine.rule-builder・cell-edit.type-editor)の画面の試験。今日は 2026-11-24 に
//! 固定する。期待値は要求の受け入れの例から取る。要求の確かめは stest(tests/test_rule_builder_e2e.rs)で、ここは
//! 窓の動きを細かく見る(印は付けない)。

use super::keymap::Mode;
use super::test_chart::{boot, md, screen};
use super::test_screen::{col_named, press, typing};
use super::*;
use mdgrid::i18n::{scoped, Lang};
use mdgrid::source::NewValue;
use mdgrid::types;
use ratatui::crossterm::event::KeyCode;

const TYPES: &str = "[types]\n\"繰り返し\" = \"recurrence\"\n";

fn app(tag: &str, notes: &[(&str, &str)], top: &str) -> (super::test_screen::Tmp, App) {
    let (t, mut a) = boot(tag, &md(notes), top, "");
    a.today = types::parse_date("2026-11-24").unwrap();
    (t, a)
}

/// 行 `label` の列「繰り返し」のセルを開く。
fn open(a: &mut App, label: &str) {
    a.row = a
        .rows
        .iter()
        .position(|r| a.src.label(r).trim_end_matches(".md") == label)
        .unwrap_or_else(|| panic!("行 {label} が無い"));
    a.scroll_into_view();
    col_named(a, "繰り返し");
    press(a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Edit);
}

fn keys(a: &mut App, ks: &[KeyCode]) {
    for k in ks {
        press(a, *k);
    }
}

fn text_now(a: &App) -> String {
    a.input.as_ref().unwrap().text.clone()
}

fn pending(a: &App) -> Option<NewValue> {
    let row = a.rows[a.row].clone();
    a.changes.pending(&row, "繰り返し").cloned()
}

use KeyCode::{Down, Enter, Left, Right};

/// 単位を月、間隔を 3、日を 15 にする(窓に入って、単位は週から1つ右、間隔は2つ右、日は14右で Space)。
fn every_3m_15(a: &mut App) {
    keys(a, &[Down, Right, Down, Right, Right, Down]);
    for _ in 0..14 {
        press(a, Right);
    }
    press(a, KeyCode::Char(' '));
}

#[test]
fn test_builder_builds_every_3_months_on_the_15th_in_japanese() {
    let (_t, mut a) = app("builder-3m", &[("点検", "繰り返し:")], TYPES);
    open(&mut a, "点検");
    let s = screen(&a);
    assert!(s.contains("繰り返しの決まり"), "窓が出る:\n{s}");
    every_3m_15(&mut a);
    assert_eq!(text_now(&a), "3ヶ月ごと 15日");
    press(&mut a, Enter);
    assert_eq!(pending(&a), Some(NewValue::Str("3ヶ月ごと 15日".into())));
}

#[test]
fn test_builder_builds_every_3_months_on_the_15th_in_english() {
    let _g = scoped(Lang::En);
    let (_t, mut a) = app("builder-3m-en", &[("check", "繰り返し:")], TYPES);
    open(&mut a, "check");
    every_3m_15(&mut a);
    assert_eq!(text_now(&a), "every 3m 15");
    press(&mut a, Enter);
    assert_eq!(pending(&a), Some(NewValue::Str("every 3m 15".into())));
}

#[test]
fn test_builder_second_monday() {
    let (_t, mut a) = app("builder-nth", &[("会議", "繰り返し:")], TYPES);
    open(&mut a, "会議");
    // 単位を月、間隔は 1 のまま、決め方を曜日で、何回目を第2、曜日は月(はじめから月)。
    keys(&mut a, &[Down, Right, Down, Down, Right, Down, Right]);
    assert_eq!(text_now(&a), "毎月 第2月曜");
    press(&mut a, Enter);
    assert_eq!(pending(&a), Some(NewValue::Str("毎月 第2月曜".into())));
}

#[test]
fn test_builder_opens_with_the_value_selected() {
    let (_t, mut a) = app(
        "builder-prefill",
        &[("支払い", "繰り返し: 毎年 6月 9月 12月 15日")],
        TYPES,
    );
    open(&mut a, "支払い");
    let s = screen(&a);
    for want in ["[年]", "[ 6]", "[ 9]", "[12]", "[15]"] {
        assert!(s.contains(want), "{want}:\n{s}");
    }
    assert!(!s.contains("[ 7]"), "{s}");
}

#[test]
fn test_builder_typing_still_works_and_untyped_column_has_no_window() {
    let (_t, mut a) = app("builder-typing", &[("日記", "繰り返し:")], TYPES);
    open(&mut a, "日記");
    typing(&mut a, "毎日");
    press(&mut a, Enter);
    assert_eq!(pending(&a), Some(NewValue::Str("毎日".into())));
    let (_u, mut b) = app("builder-untyped", &[("日記", "繰り返し:")], "");
    open(&mut b, "日記");
    assert!(!screen(&b).contains("繰り返しの決まり"));
}

#[test]
fn test_builder_left_at_top_goes_back_to_the_input_box() {
    let (_t, mut a) = app("builder-back", &[("会議", "繰り返し: 毎週 月")], TYPES);
    open(&mut a, "会議");
    keys(&mut a, &[Down, KeyCode::Up]);
    // 入力ボックスに戻ったので、←は文字のカーソルを動かし、値は変わらない。
    press(&mut a, Left);
    assert_eq!(text_now(&a), "毎週 月");
}
