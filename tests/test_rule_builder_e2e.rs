#![cfg(unix)]
//! 繰り返しの決まりの組み立ての窓(routine.rule-builder)と、型ごとの編集の窓(cell-edit.type-editor)を、本物の
//! 実行ファイルで確かめる(疑似端末 80×24)。今日は環境変数 MDGRID_TODAY で 2026-11-24 に固定する。期待値は要求の
//! 受け入れの例から取った。窓のキーは builder.rs の頭の説明(↓ で窓へ、↑↓ で項目、←→ で選ぶ、Space で切り替え、
//! Enter で登録)。unix だけ: 疑似端末の道具(tests/pty)が unix だけなので、Windows では飛ぶ。

use crate::pty;

use pty::{assert_gone, TempDir, Tui};

const DOWN: &str = "\x1b[B";
const RIGHT: &str = "\x1b[C";

/// 印に `[types]` の「繰り返し」= recurrence(`typed` が偽なら書かない)と表 `t`(`extra` は表の設定)、表のノート。
fn root(tag: &str, typed: bool, extra: &str, notes: &[(&str, &str)]) -> TempDir {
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
        format!("{types}[[table]]\nname = \"T\"\npath = \"t\"\n{extra}"),
    )
    .unwrap();
    for (n, body) in notes {
        std::fs::write(h.join("t").join(n), body).unwrap();
    }
    home
}

const EMPTY: &str = "---\n繰り返し:\n---\n";

/// 空のセルの組み立ての窓で、単位を月、間隔を 3、日を 15 にして登録し、保存の確かめの差分の `+繰り返し:` の行を返す。
fn build_every_3m_15(tag: &str, lang: &str, title: &str, want: &str) -> String {
    let home = root(tag, true, "", &[("a.md", EMPTY)]);
    let mut tui = Tui::spawn(
        &["t"],
        home.path(),
        &[("MDGRID_TODAY", "2026-11-24"), ("LANG", lang)],
    );
    tui.wait_until("表が出る", |s| {
        s.contains("繰り返し") && s.contains(">a")
    });
    tui.send("\r");
    tui.wait_until("組み立ての窓が出る", |s| s.contains(title));
    // 窓に入って、単位は週から1つ右で月、間隔は2つ右で 3、日は 1 から14右で 15 にして Space。
    tui.send(&format!("{DOWN}{RIGHT}{DOWN}{RIGHT}{RIGHT}{DOWN}"));
    tui.send(&RIGHT.repeat(14));
    tui.send(" ");
    tui.wait_until("入力ボックスの文字が決まりになる", |s| {
        s.contains(want)
    });
    tui.send("\r");
    // Ctrl+S: 保存の確かめ(ためた変更の差分)。数で始まる文字は、書き戻しが YAML の文字として引用符で
    // 囲む(値は同じ1行の文字)。
    tui.send("\x13");
    tui.wait_until("差分に決まりが出る", |s| {
        s.lines()
            .any(|l| l.contains("+繰り返し:") && l.contains(want))
    });
    let line = tui
        .screen()
        .lines()
        .find(|l| l.contains("+繰り返し:"))
        .unwrap_or_default()
        .to_string();
    assert_gone(tui.stop());
    line
}

#[test]
fn test_rule_builder_every_3_months_japanese_e2e() {
    // [stest -> req~routine.rule-builder~1] 日本語の画面で、単位に月・間隔に 3・日に 15 を選んで登録 → `3ヶ月ごと 15日` がためる変更。
    let line = build_every_3m_15(
        "builder-ja-e2e",
        "ja_JP.UTF-8",
        "繰り返しの決まり",
        "3ヶ月ごと 15日",
    );
    assert!(line.contains("3ヶ月ごと 15日"), "{line}");
}

#[test]
fn test_rule_builder_every_3_months_english_e2e() {
    // [stest -> req~routine.rule-builder~1] 英語の画面で同じに選んで登録 → `every 3m 15` がためる変更。
    let line = build_every_3m_15(
        "builder-en-e2e",
        "en_US.UTF-8",
        "Build a repeat rule",
        "every 3m 15",
    );
    assert!(line.contains("every 3m 15"), "{line}");
}

#[test]
fn test_rule_builder_opens_with_the_value_selected_e2e() {
    // [stest -> req~routine.rule-builder~1] 値が `毎年 6月 9月 12月 15日` のセルを直す → 単位は年、月は 6・9・12、日は 15 が選ばれている。
    let home = root(
        "builder-prefill-e2e",
        true,
        "",
        &[("a.md", "---\n繰り返し: 毎年 6月 9月 12月 15日\n---\n")],
    );
    let mut tui = Tui::spawn(&["t"], home.path(), &[("MDGRID_TODAY", "2026-11-24")]);
    tui.wait_until("表が出る", |s| s.contains("毎年 6月"));
    tui.send("\r");
    tui.wait_until("組み立ての窓が出る", |s| {
        s.contains("繰り返しの決まり")
    });
    let s = tui.screen();
    for want in ["[年]", "[ 6]", "[ 9]", "[12]", "[15]"] {
        assert!(s.contains(want), "{want}:\n{s}");
    }
    assert!(!s.contains("[ 7]") && !s.contains("[16]"), "{s}");
    tui.send("\x1b");
    assert_gone(tui.stop());
}

#[test]
fn test_rule_builder_second_monday_e2e() {
    // [stest -> req~routine.rule-builder~1] 単位に月、決め方に曜日、何回目に第2、曜日に月を選んで登録 → `毎月 第2月曜`。
    let home = root("builder-nth-e2e", true, "", &[("a.md", EMPTY)]);
    let mut tui = Tui::spawn(&["t"], home.path(), &[("MDGRID_TODAY", "2026-11-24")]);
    tui.wait_until("表が出る", |s| {
        s.contains("繰り返し") && s.contains(">a")
    });
    tui.send("\r");
    tui.wait_until("組み立ての窓が出る", |s| {
        s.contains("繰り返しの決まり")
    });
    // 単位を月(週から1つ右)、間隔は 1 のまま、決め方を曜日で、何回目を第2、曜日ははじめから月。
    tui.send(&format!("{DOWN}{RIGHT}{DOWN}{DOWN}{RIGHT}{DOWN}{RIGHT}"));
    tui.wait_until("入力ボックスの文字が決まりになる", |s| {
        s.contains("毎月 第2月曜")
    });
    tui.send("\r");
    tui.send("\x13");
    tui.wait_for("+繰り返し: 毎月 第2月曜");
    assert_gone(tui.stop());
}

#[test]
fn test_type_editor_shows_input_and_window_and_typing_works_e2e() {
    // [stest -> req~cell-edit.type-editor~1] 型が `recurrence` の列のセルで Enter → 入力ボックスと組み立ての窓が出る。
    // 入力ボックスに `毎日` と打って Enter → `毎日` がためる変更になり、保存するとノートの値は1行の文字。
    let home = root("type-editor-e2e", true, "", &[("a.md", EMPTY)]);
    let mut tui = Tui::spawn(&["t"], home.path(), &[("MDGRID_TODAY", "2026-11-24")]);
    tui.wait_until("表が出る", |s| {
        s.contains("繰り返し") && s.contains(">a")
    });
    tui.send("\r");
    tui.wait_until("組み立ての窓が出る", |s| {
        s.contains("繰り返しの決まり")
    });
    tui.send("毎日");
    tui.wait_until("打った文字が出る", |s| s.contains("毎日"));
    tui.send("\r");
    tui.wait_until("窓が閉じる", |s| !s.contains("繰り返しの決まり"));
    tui.send("\x13");
    tui.wait_for("+繰り返し: 毎日");
    tui.send("\r");
    tui.wait_until("保存した", |s| !s.contains("+繰り返し"));
    assert_gone(tui.stop());
    assert_eq!(
        std::fs::read_to_string(home.path().join("t/a.md")).unwrap(),
        "---\n繰り返し: 毎日\n---\n"
    );
}

#[test]
fn test_type_editor_in_the_new_note_window_e2e() {
    // [stest -> req~cell-edit.type-editor~1] 型が `recurrence` の列を `ask` に入れた表の新しいノートの窓で、その欄に移ると
    // 組み立ての窓が出る(欄の候補の窓の置き場)。
    let home = root(
        "type-editor-new-note-e2e",
        true,
        "[table.new_note]\nask = [\"繰り返し\"]\n",
        &[("a.md", EMPTY)],
    );
    let mut tui = Tui::spawn(&["t"], home.path(), &[("MDGRID_TODAY", "2026-11-24")]);
    tui.wait_until("表が出る", |s| {
        s.contains("繰り返し") && s.contains(">a")
    });
    tui.send("a");
    tui.wait_until("新しいノートの窓が出る", |s| {
        s.contains("新しいノート")
    });
    tui.send("x\r");
    tui.wait_until("組み立ての窓が出る", |s| {
        s.contains("繰り返しの決まり")
    });
    tui.send("\x1b");
    assert_gone(tui.stop());
}

#[test]
fn test_type_editor_untyped_column_has_only_the_input_box_e2e() {
    // [stest -> req~cell-edit.type-editor~1] 型を書いていない文字の列のセルで Enter → 入力ボックスだけ。
    let home = root(
        "type-editor-untyped-e2e",
        false,
        "",
        &[("a.md", "---\n繰り返し: x\n---\n")],
    );
    let mut tui = Tui::spawn(&["t"], home.path(), &[("MDGRID_TODAY", "2026-11-24")]);
    tui.wait_until("表が出る", |s| {
        s.contains("繰り返し") && s.contains(">a")
    });
    tui.send("\r");
    tui.wait_until("入力ボックスが出る", |s| s.contains("Enter 確定"));
    tui.send("y");
    tui.wait_until("打った文字が出る", |s| s.contains(">a      y"));
    assert!(
        !tui.screen().contains("繰り返しの決まり"),
        "{}",
        tui.screen()
    );
    tui.send("\x1b");
    assert_gone(tui.stop());
}
