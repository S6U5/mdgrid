//! 列の型 `recurrence`(specs/requirements/routine.md の routine.rule-type-check・routine.rule-type-writes)を、本物の
//! 実行ファイルで確かめる: `--check` の読めない決まりの行、`--new-note --set` の次の3回の日と読めない決まりの拒み、
//! `--apply` の読めない決まりの拒み。今日は `MDGRID_TODAY=2026-11-24`(火)。期待値は要求の受け入れの例から取った。
//! MCP の `update` は tests/test_mcp.rs。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// 印に `[types]` の「繰り返し」= recurrence と表 `t` を書いた台帳と、表のノート。
fn ledger(name: &str, notes: &[(&str, &str)]) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "mdgrid-rule-type-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(root.join(".mdgrid")).unwrap();
    std::fs::create_dir_all(root.join("t")).unwrap();
    std::fs::write(
        root.join(".mdgrid/workspace.toml"),
        "[types]\n\"繰り返し\" = \"recurrence\"\n\n[[table]]\nname = \"T\"\npath = \"t\"\n",
    )
    .unwrap();
    for (n, body) in notes {
        std::fs::write(root.join("t").join(n), body).unwrap();
    }
    root
}

fn run(root: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mdgrid"));
    c.current_dir(root)
        .args(args)
        .env("XDG_CONFIG_HOME", root.join("cfg"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("LANG", "ja_JP.UTF-8")
        .env("MDGRID_TODAY", "2026-11-24")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("MDGRID_CONFIG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    if let Some(s) = stdin {
        child.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
    }
    drop(child.stdin.take());
    child.wait_with_output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

const KAKEI: &str = "---\n繰り返し: 月の終わりごろ\n---\n";
const SEIKYU: &str = "---\n繰り返し: 毎月 末日\n---\n";

#[test]
fn test_rule_type_check_reports_only_the_unreadable_rule() {
    // [utest -> req~routine.rule-type-check~1] `月の終わりごろ` の「家計」と `毎月 末日` の「請求」→ `--check` は
    // 「家計」のパスを持つ `<パス>:<行>: <列>: 読めない決まり: <値>` の1行だけを出す。
    let root = ledger("check", &[("家計.md", KAKEI), ("請求.md", SEIKYU)]);
    let o = run(&root, &["t", "--check"], None);
    assert_eq!(o.status.code(), Some(1), "{}\n{}", out(&o), err(&o));
    assert_eq!(
        out(&o).lines().collect::<Vec<_>>(),
        ["t/家計.md:2: 繰り返し: 読めない決まり: 月の終わりごろ"],
        "{}",
        err(&o)
    );
}

#[test]
fn test_rule_type_new_note_prints_the_next_three_dates() {
    // [stest -> req~routine.rule-type-writes~1] `--new-note 会議 --set 繰り返し=毎月 第2火曜` → ノートができ、標準エラーに
    // 2026-12-08・2027-01-12・2027-02-09。
    let root = ledger("new-note", &[]);
    let o = run(
        &root,
        &["t", "--new-note", "会議", "--set", "繰り返し=毎月 第2火曜"],
        None,
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let note = std::fs::read_to_string(root.join("t/会議.md")).unwrap();
    assert!(note.contains("繰り返し: 毎月 第2火曜"), "{note}");
    let e = err(&o);
    for d in ["2026-12-08", "2027-01-12", "2027-02-09"] {
        assert!(e.contains(d), "{d}: {e}");
    }
}

#[test]
fn test_rule_type_new_note_refuses_an_unreadable_rule() {
    // [stest -> req~routine.rule-type-writes~1] `--set 繰り返し=毎週かも` → ノートを作らず、列と値と書ける形の例を出す。
    let root = ledger("new-note-bad", &[]);
    let o = run(
        &root,
        &["t", "--new-note", "掃除", "--set", "繰り返し=毎週かも"],
        None,
    );
    assert_ne!(o.status.code(), Some(0), "{}", out(&o));
    assert!(!root.join("t/掃除.md").exists());
    let e = err(&o);
    assert!(
        e.contains("繰り返し") && e.contains("毎週かも") && e.contains("毎月 第2火曜"),
        "{e}"
    );
}

#[test]
fn test_rule_type_apply_refuses_an_unreadable_rule() {
    // [stest -> req~routine.rule-type-writes~1] `--apply` で「繰り返し」に `毎週かも` を渡す → 理由を1行出し、
    // どの行も書かない(cli.apply の決まり: 理由が1つでもあれば書かない)。
    let root = ledger("apply", &[("家計.md", SEIKYU), ("請求.md", SEIKYU)]);
    let o = run(
        &root,
        &["t", "--print", "--with-path", "--format", "json"],
        None,
    );
    assert!(o.status.success(), "{}", err(&o));
    let json = out(&o).replacen("毎月 末日", "毎週かも", 1);
    let o = run(&root, &["t", "--apply", "-", "--yes"], Some(&json));
    assert_eq!(o.status.code(), Some(2), "{}\n{}", out(&o), err(&o));
    let e = err(&o);
    assert!(
        e.contains("繰り返し") && e.contains("毎週かも") && e.contains("読めない決まり"),
        "{e}"
    );
    for n in ["家計.md", "請求.md"] {
        assert_eq!(
            std::fs::read_to_string(root.join("t").join(n)).unwrap(),
            SEIKYU
        );
    }
}
