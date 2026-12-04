#![cfg(unix)]
//! 既定のキーの変更の知らせ(keyboard.changes-notice)の、本物の実行ファイルでの確かめ(端末 80×24)。
//! 今の版は `MDGRID_VERSION` で 0.9.0 に固定し(台帳に 0.9 の行がある)、前に起動した版は状態の置き場の `version` に書く。

use crate::pty;

use pty::{TempDir, Tui};

/// 表 `t` と、前に起動した版の記録(`last`。None なら記録なし = 初めての起動)を持つ根。設定に `config` を書く。
fn root(tag: &str, last: Option<&str>, config: &str) -> TempDir {
    let home = TempDir::new(tag);
    let h = home.path();
    let w = |rel: &str, text: &str| {
        let p = h.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w("t/alpha.md", "---\nstatus: todo\n---\n");
    w("t/beta.md", "---\nstatus: done\n---\n");
    w("config/mdgrid/config.toml", config);
    std::fs::create_dir_all(h.join("state/mdgrid")).unwrap();
    if let Some(v) = last {
        w("state/mdgrid/version", &format!("{v}\n"));
    }
    home
}

const NOW: &[(&str, &str)] = &[("MDGRID_VERSION", "0.9.0")];

const TITLE: &str = "既定のキーが変わった(0.8 → 0.9)";

/// 表の画面(知らせの窓が無い)。
fn is_table(s: &str) -> bool {
    s.contains("alpha") && s.contains("▦ 表 ▾") && !s.contains("既定のキーが変わった")
}

fn version_file(home: &TempDir) -> String {
    std::fs::read_to_string(home.path().join("state/mdgrid/version"))
        .unwrap_or_default()
        .trim()
        .to_string()
}

#[test]
fn test_key_changes_notice_once_e2e() {
    // [stest -> req~keyboard.changes-notice~1] 前に 0.8 で起動した記録があり 0.9 で起動 → 表の上の窓に、変わったキーと
    // `base = "0.8"` の書き方が出る。Enter で閉じて表。終えてもう一度起動すると知らせない。
    let home = root("key-notice-e2e", Some("0.8.0"), "");
    let mut tui = Tui::spawn(&["t", "--no-color"], home.path(), NOW);
    tui.wait_until("知らせの窓", |s| {
        s.contains(TITLE) && s.contains("base = \"0.8\"") && s.contains("カンバン")
    });
    tui.send("\r");
    tui.wait_until("閉じて表", is_table);
    tui.send("q");
    assert_eq!(tui.wait_exit(), 0);
    assert_eq!(version_file(&home), "0.9.0");
    let mut again = Tui::spawn(&["t", "--no-color"], home.path(), NOW);
    again.wait_until("表が出る", |s| {
        s.contains("alpha") && s.contains("1/2行")
    });
    again.send_settle("j");
    assert!(is_table(&again.screen()), "{}", again.screen());
    again.send("q");
    assert_eq!(again.wait_exit(), 0);
}

#[test]
fn test_key_changes_no_notice_first_run_or_with_base_e2e() {
    // [stest -> req~keyboard.changes-notice~1] 前に起動した記録が無い(初めての起動)ときと、`[keys] base = "0.8"` を
    // 書いているときは、0.9 で起動しても知らせない(初めての起動でも今の版は書く)。
    for (tag, last, config) in [
        ("key-notice-first", None, ""),
        ("key-notice-base", Some("0.8.0"), "[keys]\nbase = \"0.8\"\n"),
    ] {
        let home = root(tag, last, config);
        let mut tui = Tui::spawn(&["t", "--no-color"], home.path(), NOW);
        tui.wait_until("表が出る", |s| {
            s.contains("alpha") && s.contains("1/2行")
        });
        tui.send_settle("j");
        assert!(is_table(&tui.screen()), "{tag}:\n{}", tui.screen());
        tui.send("q");
        assert_eq!(tui.wait_exit(), 0);
        assert_eq!(version_file(&home), "0.9.0", "{tag}");
    }
}
