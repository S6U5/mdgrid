//! 既定のキーの変更の知らせの試験(keyboard.changes-notice)。版は台帳の行のある 0.8 → 0.9 で確かめる。

use super::*;
use crate::ui::test_screen::{buffer, make, press, text, Tmp};
use ratatui::crossterm::event::KeyCode;

fn table() -> (Tmp, App) {
    make("key_notice", &[("a.md", "---\nstatus: todo\n---\n")])
}

#[test]
fn test_version_record_first_and_again() {
    // [utest -> req~keyboard.changes-notice~1] 前に起動した記録が無ければ(初めての起動)前の版は無く、今の版を書く。
    // 次の起動では書いた版を読む。
    let tmp = Tmp::new("key_version_record");
    let dir = tmp.0.join("state");
    assert_eq!(remember_version(&dir), None);
    let file = mdgrid::textfile::read_text(dir.join(VERSION_FILE)).unwrap();
    assert_eq!(file.trim(), key_ledger::current_text());
    assert_eq!(remember_version(&dir), Some(Version::current()));
}

#[test]
fn test_notice_lists_changes_and_how_to_keep_old_keys() {
    // [utest -> req~keyboard.changes-notice~1] 前に 0.8 で起動した記録があり、0.9 で既定のキーを変えた(台帳の行) → 0.9 で
    // 起動すると、変わったキー(カンバンの `<` など)と、`[keys] base = "0.8"` の書き方を知らせる。Enter で閉じて表に戻る。
    let (_t, mut a) = table();
    a.notice_since(Version(0, 8), Version(0, 9), &Config::default());
    assert_eq!(a.mode, Mode::KeyChanges);
    let s = text(&buffer(&a));
    assert!(s.contains("既定のキーが変わった(0.8 → 0.9)"), "{s}");
    assert!(
        s.lines().any(|l| l.contains("カンバン") && l.contains('<')),
        "{s}"
    );
    assert!(s.contains("base = \"0.8\""), "{s}");
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Table);
    assert!(a.key_changes.is_none());
}

#[test]
fn test_no_notice_when_nothing_changed_since_last_run() {
    // [utest -> req~keyboard.changes-notice~1] 0.9 で一度起動して知らせを閉じた(記録は 0.9) → もう一度起動しても知らせない。
    let (_t, mut a) = table();
    a.notice_since(Version(0, 9), Version(0, 9), &Config::default());
    assert_eq!(a.mode, Mode::Table);
}

#[test]
fn test_no_notice_with_base() {
    // [utest -> req~keyboard.changes-notice~1] `[keys] base = "0.8"` を書いていれば、0.9 で起動しても知らせない。
    let (_t, mut a) = table();
    let c = Config {
        keys_base: Some("0.8".into()),
        ..Config::default()
    };
    a.notice_since(Version(0, 8), Version(0, 9), &c);
    assert_eq!(a.mode, Mode::Table);
}

#[test]
fn test_no_notice_when_every_changed_key_is_in_config() {
    // [utest -> req~keyboard.changes-notice~1] 前に 0.8 で起動した記録があり、0.9 で変わったキーを全部 `[keys.<モード>]` に
    // 書いている → 効いているキーは変わらないので知らせない。1つでも書いていなければ、そのキーを知らせる。
    let (_t, mut a) = table();
    let changed = key_ledger::changed_since(Version(0, 8), Version(0, 9), false, &[]);
    assert!(!changed.is_empty());
    let all: Vec<(String, String, String)> = changed
        .iter()
        .map(|c| {
            (
                c.mode.name().to_string(),
                c.key.to_string(),
                c.after.map_or("none", Action::name).to_string(),
            )
        })
        .collect();
    let c = Config {
        keys: all.clone(),
        ..Config::default()
    };
    a.notice_since(Version(0, 8), Version(0, 9), &c);
    assert_eq!(a.mode, Mode::Table);
    let c = Config {
        keys: all[1..].to_vec(),
        ..Config::default()
    };
    a.notice_since(Version(0, 8), Version(0, 9), &c);
    assert_eq!(a.mode, Mode::KeyChanges);
    assert_eq!(a.key_changes.as_ref().unwrap().changes.len(), 1);
}
