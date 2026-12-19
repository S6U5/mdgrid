//! 繰り返しの決まりの組み立ての窓(routine.rule-builder・cell-edit.type-editor)と、決まりを書き直す
//! 操作(routine.rule-rewrite)の画面の試験。今日は 2026-11-24 に固定する。期待値は要求の受け入れの例から取る。
//! 窓の要求の確かめは stest(tests/test_rule_builder_e2e.rs)で、ここは窓の動きを細かく見る(窓の試験には印を
//! 付けない)。書き直しは utest の印を付ける。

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

// ---- routine.rule-rewrite ----

/// 行 `label` に移る。
fn go(a: &mut App, label: &str) {
    a.row = a
        .rows
        .iter()
        .position(|r| a.src.label(r).trim_end_matches(".md") == label)
        .unwrap_or_else(|| panic!("行 {label} が無い"));
    a.scroll_into_view();
}

fn pending_of(a: &App, label: &str) -> Option<NewValue> {
    let r = a
        .rows
        .iter()
        .find(|r| a.src.label(r).trim_end_matches(".md") == label)
        .unwrap();
    a.changes.pending(r, "繰り返し").cloned()
}

#[test]
fn test_rule_rewrite_rewrites_readable_rules_in_the_screen_language() {
    // [utest -> req~routine.rule-rewrite~1] 日本語の画面で `every 3m 15` と `月の終わりごろ` の2つのセルを選んで
    // 「決まりを書き直す」→ 1つめが `3ヶ月ごと 15日` のためる変更になり、2つめは変わらない。
    let (_t, mut a) = app(
        "rewrite",
        &[
            ("点検", "繰り返し: every 3m 15"),
            ("家計", "繰り返し: 月の終わりごろ"),
        ],
        TYPES,
    );
    col_named(&mut a, "繰り返し");
    go(&mut a, "点検");
    press(&mut a, KeyCode::Char(' '));
    go(&mut a, "家計");
    press(&mut a, KeyCode::Char(' '));
    a.apply(super::keymap::Action::RuleRewrite);
    assert_eq!(
        pending_of(&a, "点検"),
        Some(NewValue::Str("3ヶ月ごと 15日".into()))
    );
    assert_eq!(pending_of(&a, "家計"), None);
    press(&mut a, KeyCode::Char('u'));
    assert_eq!(a.changes.count(), 0, "1手で戻る");
}

#[test]
fn test_rule_rewrite_needs_a_recurrence_column() {
    // [utest -> req~routine.rule-rewrite~1] 型が `recurrence` でない列では書き直さず、理由を出す。
    let (_t, mut a) = app("rewrite-untyped", &[("点検", "繰り返し: every 3m 15")], "");
    col_named(&mut a, "繰り返し");
    a.apply(super::keymap::Action::RuleRewrite);
    assert_eq!(pending_of(&a, "点検"), None);
    assert!(a
        .message
        .as_deref()
        .is_some_and(|m| m.contains("recurrence")));
}
