#![cfg(unix)]
//! 保存したあとの取り消し(write-back.undo-save・write-back.undo-save-message)を、本物の実行ファイルを疑似端末で
//! 動かして確かめる。キーだけで、開く → 直して保存 → `u` で取り消す → Ctrl+R でやり直す → 抜ける、を通す。
//! 期待値は specs/requirements/write-back.md の「保存の取り消し」の受け入れの例から。

use crate::pty;

use pty::{assert_gone, wait_file, TempDir, Tui};

const A: &str = "---\nstatus:\n---\n本文 A\n";
const B: &str = "---\nstatus:\n---\n本文 B\n";

#[test]
fn test_undo_and_redo_a_save_with_keys_only() {
    // [stest -> req~write-back.undo-save~1, req~write-back.undo-save-message~1, req~write-back.redo-save~1] a.md と b.md を直して保存 → `u` で2つとも保存の前のバイトに戻り、取り消したことと名前が出る → Ctrl+R で書き直す → q で抜ける。
    let home = TempDir::new("undo-save-e2e");
    let vault = home.path().join("vault");
    std::fs::create_dir_all(&vault).unwrap();
    for d in ["config", "state"] {
        std::fs::create_dir_all(home.path().join(d)).unwrap();
    }
    let (a, b) = (vault.join("a.md"), vault.join("b.md"));
    std::fs::write(&a, A).unwrap();
    std::fs::write(&b, B).unwrap();
    let mut t = Tui::spawn(&[vault.to_str().unwrap()], home.path(), &[]);
    t.wait_for("a");
    for (row, value) in [("", "done"), ("j", "wip")] {
        t.send_settle(row);
        t.send("\r");
        t.wait_for("Enter 確定");
        t.send_settle(value);
        t.send_settle("\r");
        t.wait_for(value);
    }
    t.send("\x13"); // Ctrl+S → 保存の確認
    t.wait_for("+status: done");
    t.send("\r");
    let saved_a = wait_file(&a, &t, |s| s.contains("done"));
    let saved_b = wait_file(&b, &t, |s| s.contains("wip"));
    t.send("u");
    t.wait_for("保存を取り消した");
    let s = t.screen();
    assert!(s.contains("a.md") && s.contains("b.md"), "画面:\n{s}");
    t.wait_for("未保存 2");
    assert_eq!(wait_file(&a, &t, |s| s == A), A);
    assert_eq!(wait_file(&b, &t, |s| s == B), B);
    t.send("\x12"); // Ctrl+R
    t.wait_for("保存をやり直した");
    assert_eq!(wait_file(&a, &t, |s| s.contains("done")), saved_a);
    assert_eq!(wait_file(&b, &t, |s| s.contains("wip")), saved_b);
    t.wait_for("未保存 0");
    t.send("q");
    assert_eq!(t.wait_exit(), 0);
    assert_gone(t.stop());
}
