//! ビューの設定の画面の「反映」のキー(navigation.settings-apply-key): どの区画からでも `Ctrl+s` で反映して閉じる。

use super::keymap::Mode;
use super::settings::Sec;
use super::test_screen::{ctrl, press};
use super::test_settings_screen::{draft, folder, open, section};
use ratatui::crossterm::event::KeyCode;

#[test]
fn test_apply_key_applies_from_the_columns_section() {
    // [utest -> req~navigation.settings-apply-key~1] 列の区画で列を1つ隠し、ボタンの区画へ動かずに Ctrl+s → 閉じて、表からその列が消える。
    let (_t, mut a) = folder("applykey");
    let cols = a.cols.clone();
    open(&mut a);
    section(&mut a, Sec::Columns);
    let hidden = draft(&a).cols[1].0.clone();
    a.draft.as_mut().unwrap().cols[1].1 = false;
    assert_eq!(draft(&a).sec, Sec::Columns);
    ctrl(&mut a, 's');
    assert_eq!(a.mode, Mode::Table);
    assert!(a.draft.is_none());
    assert_eq!(a.cols.len(), cols.len() - 1);
    assert!(!a.cols.contains(&hidden));
}

#[test]
fn test_apply_key_waits_while_a_picker_is_open() {
    // [utest -> req~navigation.settings-apply-key~1] 値を選ぶ一覧を開いているあいだは反映せず、設定の画面は開いたまま。
    let (_t, mut a) = folder("applykeypick");
    let cols = a.cols.clone();
    open(&mut a);
    a.draft.as_mut().unwrap().cols[1].1 = false;
    section(&mut a, Sec::Filters);
    press(&mut a, KeyCode::Enter);
    assert!(draft(&a).pick.is_some());
    ctrl(&mut a, 's');
    assert_eq!(a.mode, Mode::Settings);
    assert!(draft(&a).pick.is_some());
    assert_eq!(a.cols, cols);
}

#[test]
fn test_apply_key_is_in_the_settings_help() {
    // [utest -> req~navigation.settings-apply-key~1] 設定の画面のヘルプに、反映のキーが載っている。
    let (_t, mut a) = folder("applykeyhelp");
    open(&mut a);
    let lines: Vec<String> = super::help::help_lines(&a, Mode::Settings, 79)
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert!(
        lines.iter().any(|l| l.contains("^S") && l.contains("反映")),
        "{lines:#?}"
    );
}
