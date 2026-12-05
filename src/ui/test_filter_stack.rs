//! 絞り込みを積み重ねて1段ずつ戻す(navigation.filter-stack・navigation.filter-stack-esc・
//! navigation.filter-stack-message)。

use super::keymap::Action;
use super::test_screen::{ch, col_named, ctrl, make, press, typing};
use super::*;
use ratatui::crossterm::event::KeyCode;

/// 10 行: 「会議」を含むのは 4 行で、そのうち status が todo は 2 行。
fn notes() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, (title, status)) in [
        ("会議の準備", "todo"),
        ("会議の記録", "todo"),
        ("会議室", "done"),
        ("定例の会議", "doing"),
        ("買い物", "todo"),
        ("掃除", "todo"),
        ("読書", "done"),
        ("散歩", "doing"),
        ("料理", "todo"),
        ("洗濯", "done"),
    ]
    .iter()
    .enumerate()
    {
        out.push((
            format!("n{i}.md"),
            format!("---\ntitle: {title}\nstatus: {status}\n---\n"),
        ));
    }
    out
}

fn open(name: &str) -> (super::test_screen::Tmp, App) {
    let owned = notes();
    let refs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    make(name, &refs)
}

/// `\` で語を打って Enter。
fn search(a: &mut App, word: &str) {
    ch(a, '\\');
    typing(a, word);
    press(a, KeyCode::Enter);
}

/// status が todo の行で `,`。
fn same_todo(a: &mut App) {
    col_named(a, "status");
    a.row = a
        .rows
        .iter()
        .position(|r| a.plain(r, "status") == "todo")
        .unwrap();
    ch(a, ',');
}

#[test]
fn test_filter_stack_back_one_step() {
    // [utest -> req~navigation.filter-stack~2] 「会議」(4 行)→ `,` で todo(2 行)→ Ctrl+o で 4 行 → Ctrl+o で 10 行。
    let (_t, mut a) = open("fsback");
    assert_eq!(a.rows.len(), 10);
    search(&mut a, "会議");
    assert_eq!(a.rows.len(), 4);
    same_todo(&mut a);
    assert_eq!(a.rows.len(), 2);
    ctrl(&mut a, 'o');
    assert_eq!(a.rows.len(), 4);
    assert_eq!(a.filter.as_deref(), Some("会議"));
    ctrl(&mut a, 'o');
    assert_eq!(a.rows.len(), 10);
    ctrl(&mut a, 'o');
    assert_eq!(a.rows.len(), 10);
    let m = a.message.clone().unwrap();
    assert!(m.contains("戻す絞り込みの段が無い"), "{m}");
}

#[test]
fn test_filter_stack_typing_is_one_step() {
    // [utest -> req~navigation.filter-stack~2] 打ち直した語は1段。1字ずつ打った途中は段にしない。
    let (_t, mut a) = open("fstype");
    search(&mut a, "会議");
    ch(&mut a, '\\');
    typing(&mut a, "の");
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.filter.as_deref(), Some("会議の"));
    ctrl(&mut a, 'o');
    assert_eq!(a.filter.as_deref(), Some("会議"));
    assert_eq!(a.rows.len(), 4);
}

#[test]
fn test_filter_stack_esc_can_be_undone() {
    // [utest -> req~navigation.filter-stack-esc~1] Esc で解いたあと Ctrl+o で、語と同じ値の両方に戻る。
    let (_t, mut a) = open("fsesc");
    search(&mut a, "会議");
    same_todo(&mut a);
    assert_eq!(a.rows.len(), 2);
    press(&mut a, KeyCode::Esc);
    assert_eq!(a.rows.len(), 10);
    ctrl(&mut a, 'o');
    assert_eq!(a.rows.len(), 2);
    assert_eq!(a.filter.as_deref(), Some("会議"));
    assert_eq!(a.same.len(), 1);
}

#[test]
fn test_filter_stack_message_counts_left() {
    // [utest -> req~navigation.filter-stack-message~1] 2段絞って Ctrl+o →「絞り込みを1段戻した(あと 1 段)」。
    let (_t, mut a) = open("fsmsg");
    search(&mut a, "会議");
    same_todo(&mut a);
    ctrl(&mut a, 'o');
    let m = a.message.clone().unwrap();
    assert!(m.contains("絞り込みを1段戻した(あと 1 段)"), "{m}");
}

#[test]
fn test_filter_stack_palette() {
    // [utest -> req~navigation.filter-stack~2] パレットの「絞り込みを1段戻す」でも戻る。
    let (_t, mut a) = open("fspal");
    search(&mut a, "会議");
    assert_eq!(a.rows.len(), 4);
    ch(&mut a, ':');
    typing(&mut a, "絞り込みを1段戻す");
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.rows.len(), 10);
    let _ = Action::FilterBack;
}
