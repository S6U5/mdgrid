#![cfg(unix)]
//! 列の型 `recurrence`(routine.rule-type・routine.rule-type-table)を、本物の実行ファイルで確かめる(疑似端末 80×24)。
//! 今日は環境変数 MDGRID_TODAY で 2026-11-24(火)に固定する。期待値は要求の受け入れの例から取った。
//! unix だけ: 疑似端末の道具(tests/pty)が unix だけなので、Windows では飛ぶ。

use crate::pty;

use pty::{assert_gone, TempDir, Tui};

/// 印に `[types]` の「繰り返し」= recurrence(`typed` が偽なら書かない)と表 `t`、表のノート。
fn root(tag: &str, typed: bool, notes: &[(&str, &str)]) -> TempDir {
    let home = TempDir::new(tag);
    let h = home.path();
    for d in ["t", "state", ".mdgrid"] {
        std::fs::create_dir_all(h.join(d)).unwrap();
    }
    let types = if typed {
        "[types]\n\"繰り返し\" = \"recurrence\"\n\n"
    } else {
        ""
    };
    std::fs::write(
        h.join(".mdgrid/workspace.toml"),
        format!("{types}[[table]]\nname = \"T\"\npath = \"t\"\n"),
    )
    .unwrap();
    for (n, body) in notes {
        std::fs::write(h.join("t").join(n), body).unwrap();
    }
    home
}

/// 画面のうち、`needle` を含む行。
fn line_with(s: &str, needle: &str) -> Option<String> {
    s.lines().find(|l| l.contains(needle)).map(str::to_string)
}

const TODAY: [(&str, &str); 1] = [("MDGRID_TODAY", "2026-11-24")];

#[test]
fn test_rule_type_shows_three_dates_e2e() {
    // [stest -> req~routine.rule-type~1] 型が `recurrence` の列のセルに `毎月 第2火曜` と打つと、欄の横に
    // 2026-12-08(火)・2027-01-12(火)・2027-02-09(火) が出る。
    let home = root(
        "rule-type-e2e",
        true,
        &[("会議.md", "---\n繰り返し:\n---\n")],
    );
    let mut tui = Tui::spawn(&["t"], home.path(), &TODAY);
    tui.wait_until("表が出る", |s| s.contains("会議"));
    tui.send("\r");
    tui.send("毎月 第2火曜");
    tui.wait_until("次の3回の日が出る", |s| {
        line_with(s, "毎月 第2火曜")
            .is_some_and(|l| l.contains("2026-12-08(火)・2027-01-12(火)・2027-02-09(火)"))
    });
    tui.send("\x1b");
    assert_gone(tui.stop());
}

#[test]
fn test_rule_type_unreadable_writes_on_enter_e2e() {
    // [stest -> req~routine.rule-type~1] `月の終わりごろ` と打つと欄の横に「読めない」が出て、Enter でためる変更になる。
    let home = root(
        "rule-type-bad-e2e",
        true,
        &[("家計.md", "---\n繰り返し:\n---\n")],
    );
    let mut tui = Tui::spawn(&["t"], home.path(), &TODAY);
    tui.wait_until("表が出る", |s| s.contains("家計"));
    tui.send("\r");
    tui.send("月の終わりごろ");
    tui.wait_until("読めないと出る", |s| {
        line_with(s, "月の終わりごろ").is_some_and(|l| l.contains("読めない"))
    });
    tui.send("\r");
    tui.wait_until("ためた値が表に出る", |s| {
        line_with(s, "月の終わりごろ").is_some_and(|l| !l.contains("読めない"))
    });
    tui.send("\x13"); // Ctrl+S: 保存の確認(ためた変更の差分)
    tui.wait_for("+繰り返し: 月の終わりごろ");
    assert_gone(tui.stop());
}

#[test]
fn test_rule_type_untyped_column_shows_nothing_e2e() {
    // [stest -> req~routine.rule-type~1] 型を書いていない列に `毎月 第2火曜` と打っても、欄の横に日も「読めない」も出ない。
    let home = root(
        "rule-type-untyped-e2e",
        false,
        &[("会議.md", "---\n繰り返し:\n---\n")],
    );
    let mut tui = Tui::spawn(&["t"], home.path(), &TODAY);
    tui.wait_until("表が出る", |s| s.contains("会議"));
    tui.send("\r");
    tui.send("毎月 第2火曜");
    tui.wait_until("打った文字が出る", |s| s.contains("毎月 第2火曜"));
    std::thread::sleep(std::time::Duration::from_millis(300));
    let s = tui.screen();
    let l = line_with(&s, "毎月 第2火曜").unwrap_or_default();
    assert!(!l.contains("2026-12-08") && !l.contains("読めない"), "{s}");
    tui.send("\x1b");
    assert_gone(tui.stop());
}

#[test]
fn test_rule_type_table_shows_next_date_and_mark_e2e() {
    // [stest -> req~routine.rule-type-table~1] 表のセルに `毎月 第2月曜` と薄い字の 12/14(月) が出て、`月の終わりごろ`
    // には型の合わない印が付く。ノートのバイトは変わらない。
    let a = "---\n繰り返し: 毎月 第2月曜\n---\n";
    let b = "---\n繰り返し: 月の終わりごろ\n---\n";
    let home = root(
        "rule-type-table-e2e",
        true,
        &[("会議.md", a), ("家計.md", b)],
    );
    let tui = Tui::spawn(&["t"], home.path(), &TODAY);
    tui.wait_until("次の回の日が出る", |s| {
        line_with(s, "毎月 第2月曜").is_some_and(|l| l.contains("12/14(月)"))
    });
    tui.wait_until("型の合わない印が出る", |s| {
        s.contains("!月の終わりごろ")
    });
    assert_gone(tui.stop());
    let h = home.path();
    assert_eq!(std::fs::read_to_string(h.join("t/会議.md")).unwrap(), a);
    assert_eq!(std::fs::read_to_string(h.join("t/家計.md")).unwrap(), b);
}
