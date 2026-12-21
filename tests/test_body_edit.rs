//! [ai.body-edit-command][ai.body-edit-frontmatter][ai.body-write][cli.check-template] `--edit-body <ファイル>` と
//! `--check --template`: 本物の実行ファイルで確かめる。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const A: &str = "---\nstatus: todo\n---\n## やること\n- 牛乳\n\n## メモ\n古いメモ\n";

/// 台帳の根 `notes/`(印 `.mdgrid/workspace.toml` に `marker` と表 `t`)と、表のノート `notes/t/a.md`。
fn ledger(name: &str, marker: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("mdgrid-body-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(root.join("notes/.mdgrid")).unwrap();
    std::fs::create_dir_all(root.join("notes/t")).unwrap();
    std::fs::write(
        root.join("notes/.mdgrid/workspace.toml"),
        format!("{marker}\n[[table]]\nname = \"T\"\npath = \"t\"\n"),
    )
    .unwrap();
    std::fs::write(root.join("notes/t/a.md"), A).unwrap();
    root
}

/// 表 `notes/t` を開いて `args` で走らせ、`input` を標準入力に渡す。
fn run(root: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mdgrid"))
        .current_dir(root)
        .arg("notes/t")
        .args(args)
        .env("XDG_CONFIG_HOME", root.join("cfg"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("LANG", "en_US.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("MDGRID_CONFIG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(mut w) = child.stdin.take() {
        let _ = w.write_all(input.as_bytes());
    }
    child.wait_with_output().unwrap()
}

fn edit(root: &Path, extra: &[&str], edits: serde_json::Value) -> Output {
    let mut args = vec!["--edit-body", "-"];
    args.extend_from_slice(extra);
    run(root, &args, &edits.to_string())
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn note(root: &Path, name: &str) -> String {
    std::fs::read_to_string(root.join("notes/t").join(name)).unwrap()
}

#[test]
fn test_edit_body_replaces_one_place() {
    // [stest -> req~ai.body-edit-command~1, req~write-back.frontmatter-only-no-body~4] replace と with で `--yes` → その1か所
    // だけが変わり、ほかのバイトは同じ(本文を直すと名指しした命令だけが本文を書く)。
    // 終了コード 0 で、標準出力に書いたノートのパス。
    let root = ledger("replace", "");
    let o = edit(
        &root,
        &["--yes"],
        serde_json::json!([{"path": "notes/t/a.md", "replace": "古いメモ", "with": "新しいメモ"}]),
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(note(&root, "a.md"), A.replace("古いメモ", "新しいメモ"));
    assert!(out(&o).contains("a.md"), "{}", out(&o));
}

#[test]
fn test_edit_body_appends_under_a_heading_and_at_the_end() {
    // [stest -> req~ai.body-edit-command~1] append と under → 「- 牛乳」の次の行に入り、空の行と「## メモ」の節はそのまま。
    // under の無い append → 本文の最後の行のあとに入る。
    let root = ledger("append", "");
    let o = edit(
        &root,
        &["--yes"],
        serde_json::json!([
            {"path": "notes/t/a.md", "append": "- 卵", "under": "## やること"},
            {"path": "notes/t/a.md", "append": "追記"},
        ]),
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(
        note(&root, "a.md"),
        "---\nstatus: todo\n---\n## やること\n- 牛乳\n- 卵\n\n## メモ\n古いメモ\n追記\n"
    );
}

#[test]
fn test_edit_body_refuses_what_it_cannot_place() {
    // [stest -> req~ai.body-edit-command~1] 本文に無い・2か所ある・空の replace と、本文に無い見出しの under → 何も書かず、
    // 理由と終了コード 2。
    let root = ledger("refuse", "");
    std::fs::write(root.join("notes/t/a.md"), format!("{A}古いメモ\n")).unwrap();
    let before = note(&root, "a.md");
    for e in [
        serde_json::json!({"path": "notes/t/a.md", "replace": "無い文字", "with": "x"}),
        serde_json::json!({"path": "notes/t/a.md", "replace": "古いメモ", "with": "x"}),
        serde_json::json!({"path": "notes/t/a.md", "replace": "", "with": "x"}),
        serde_json::json!({"path": "notes/t/a.md", "append": "x", "under": "## 無い見出し"}),
    ] {
        let o = edit(&root, &["--yes"], serde_json::json!([e]));
        assert_eq!(o.status.code(), Some(2), "{e} {}", err(&o));
        assert!(!err(&o).trim().is_empty(), "{e}");
        assert_eq!(note(&root, "a.md"), before, "{e}");
    }
}

#[test]
fn test_edit_body_one_bad_edit_writes_nothing() {
    // [stest -> req~ai.body-edit-command~1] 2つのノートへの直しで、2つ目が本文に無い → どちらも変わらず、終了コード 2。
    let root = ledger("two", "");
    std::fs::write(root.join("notes/t/b.md"), "## メモ\nb\n").unwrap();
    let o = edit(
        &root,
        &["--yes"],
        serde_json::json!([
            {"path": "notes/t/a.md", "replace": "古いメモ", "with": "新しい"},
            {"path": "notes/t/b.md", "replace": "無い", "with": "x"},
        ]),
    );
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert_eq!(note(&root, "a.md"), A);
    assert_eq!(note(&root, "b.md"), "## メモ\nb\n");
}

#[test]
fn test_edit_body_refuses_a_stale_rev() {
    // [stest -> req~ai.body-edit-command~1] 書き出したあとに外でフロントマターを直した → その _rev の直しは何も書かず、終了コード 2。
    let root = ledger("stale", "");
    let o = run(&root, &["--print", "--with-path", "--format", "json"], "");
    let rows: serde_json::Value = serde_json::from_str(&out(&o)).unwrap();
    let rev = rows[0]["_rev"].clone();
    let outside = A.replace("todo", "doing");
    std::fs::write(root.join("notes/t/a.md"), &outside).unwrap();
    let o = edit(
        &root,
        &["--yes"],
        serde_json::json!([{"path": "notes/t/a.md", "_rev": rev, "replace": "古いメモ", "with": "x"}]),
    );
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert_eq!(note(&root, "a.md"), outside);
}

#[test]
fn test_edit_body_without_yes_shows_the_diff() {
    // [stest -> req~ai.body-edit-command~1] `--yes` も `--propose` も無し → ノートは変わらず、標準出力に本文の差分。
    let root = ledger("dry", "");
    let o = edit(
        &root,
        &[],
        serde_json::json!([{"path": "notes/t/a.md", "replace": "古いメモ", "with": "新しいメモ"}]),
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(note(&root, "a.md"), A);
    let d = out(&o);
    assert!(d.contains("-古いメモ") && d.contains("+新しいメモ"), "{d}");
}

#[test]
fn test_edit_body_never_reaches_the_front_matter() {
    // [stest -> req~ai.body-edit-frontmatter~1] フロントマターにだけある文字の replace → 本文に無いので何も書かず、終了コード 2。
    // フロントマターの無いノートにフロントマターを作る replace → 何も書かず、終了コード 2。
    let root = ledger("fm", "");
    let o = edit(
        &root,
        &["--yes"],
        serde_json::json!([{"path": "notes/t/a.md", "replace": "status: todo", "with": "status: done"}]),
    );
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert_eq!(note(&root, "a.md"), A);
    std::fs::write(root.join("notes/t/b.md"), "メモ\n").unwrap();
    let o = edit(
        &root,
        &["--yes"],
        serde_json::json!([{"path": "notes/t/b.md", "replace": "メモ", "with": "---\nstatus: done\n---\nメモ"}]),
    );
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    // base で断言の失敗として落ちるよう、文を添えない断言にする(trace-gate の f2p)。
    assert!(err(&o).contains("front matter"));
    assert_eq!(note(&root, "b.md"), "メモ\n");
}

#[test]
fn test_edit_body_refuses_csv_rows() {
    // [stest -> req~ai.body-edit-frontmatter~1] `.csv` の台帳の行 → 何も書かず、本文の無い行だという理由と終了コード 2。
    let root = ledger("csv", "");
    std::fs::write(root.join("notes/t.csv"), "name,status\nx,todo\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mdgrid"))
        .current_dir(&root)
        .args(["notes/t.csv", "--edit-body", "-", "--yes"])
        .env("XDG_CONFIG_HOME", root.join("cfg"))
        .env("LANG", "en_US.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let e = serde_json::json!([{"path": "notes/t.csv#1", "append": "x"}]);
    // 旗を知らない mdgrid は入力を読まずに終わるので、書けなくても止めない。
    if let Some(mut w) = child.stdin.take() {
        let _ = w.write_all(e.to_string().as_bytes());
    }
    let o = child.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(err(&o).contains("no body"));
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t.csv")).unwrap(),
        "name,status\nx,todo\n"
    );
}

#[test]
fn test_edit_body_propose_follows_ai_write() {
    // [stest -> req~ai.body-write~1] `[ai]` の無い台帳と `write = ["status", "_body"]` → `--propose` で本文が直る。
    // `write = ["status"]` → ノートは変わらず、案も置かず、`_body` を含む理由と終了コード 2。
    let e = serde_json::json!([{"path": "notes/t/a.md", "replace": "古いメモ", "with": "x"}]);
    for marker in ["", "[ai]\nwrite = [\"status\", \"_body\"]\n"] {
        let root = ledger("allowed", marker);
        let o = edit(&root, &["--propose", "メモを直す"], e.clone());
        assert_eq!(o.status.code(), Some(0), "{marker} {}", err(&o));
        assert_eq!(note(&root, "a.md"), A.replace("古いメモ", "x"), "{marker}");
    }
    let root = ledger("limited", "[ai]\nwrite = [\"status\"]\n");
    let o = edit(&root, &["--propose", "メモを直す"], e);
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(err(&o).contains("_body"), "{}", err(&o));
    assert_eq!(note(&root, "a.md"), A);
    assert!(!root.join("notes/.mdgrid/proposals").exists());
}

#[test]
fn test_edit_body_yes_and_propose_together_fail() {
    // [stest -> req~ai.body-write~1] `--yes` と `--propose` を両方 → 理由と終了コード 2。
    let root = ledger("both", "");
    let o = edit(
        &root,
        &["--yes", "--propose", "x"],
        serde_json::json!([{"path": "notes/t/a.md", "append": "x"}]),
    );
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert_eq!(note(&root, "a.md"), A);
}

#[test]
fn test_value_writes_leave_the_body_alone() {
    // [stest -> req~write-back.frontmatter-only-no-body~4] `--apply … --yes` と `--apply … --propose` で値を直す → フロントマターの
    // 外のバイトは変わらない。
    let root = ledger("values", "");
    for (from, to, flags) in [
        ("todo", "doing", vec!["--yes"]),
        ("doing", "done", vec!["--propose", "x"]),
    ] {
        let csv = format!("path,status\nnotes/t/a.md,{to}\n");
        let mut args = vec!["--apply", "-"];
        args.extend(flags);
        let before = note(&root, "a.md");
        let o = run(&root, &args, &csv);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let after = note(&root, "a.md");
        assert_eq!(after, before.replace(from, to));
        assert!(after.ends_with("## やること\n- 牛乳\n\n## メモ\n古いメモ\n"));
    }
}

/// 本文の雛形 `tpl.md`(`## やること\n## メモ\n`)の台帳と、ノート a・b・c。
fn template_ledger(name: &str) -> PathBuf {
    let root = ledger(name, "[new_note]\nbody = \"tpl.md\"\n");
    std::fs::write(root.join("notes/tpl.md"), "## やること\n## メモ\n").unwrap();
    std::fs::write(
        root.join("notes/t/a.md"),
        "## やること\n- 牛乳\n## メモ\n## 追記\n",
    )
    .unwrap();
    std::fs::write(root.join("notes/t/b.md"), "## やること\n").unwrap();
    std::fs::write(
        root.join("notes/t/c.md"),
        "---\nx: 1\n---\n## メモ\n## やること\n",
    )
    .unwrap();
    root
}

#[test]
fn test_check_template_lists_missing_and_out_of_order_headings() {
    // [stest -> req~cli.check-template~1] a は沿う(足した見出しは問わない)。b は行の番号なしで「## メモ」の行。c は「## メモ」の
    // 行の番号つきの行。終了コード 1。
    let root = template_ledger("tpl");
    let o = run(&root, &["--check", "--template"], "");
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    let text = out(&o);
    assert!(
        !text.lines().any(|l| l.starts_with("notes/t/a.md")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("notes/t/b.md: _body:") && l.contains("## メモ")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("notes/t/c.md:4: _body:") && l.contains("## メモ")),
        "{text}"
    );
}

#[test]
fn test_check_template_skips_variables_and_code() {
    // [stest -> req~cli.check-template~1] 雛形の変数の見出しは比べず、コードの囲みの中の見出しは数えない。
    let root = ledger("tplvars", "[new_note]\nbody = \"tpl.md\"\n");
    std::fs::write(root.join("notes/tpl.md"), "## {{date}}\n## メモ\n").unwrap();
    std::fs::write(root.join("notes/t/a.md"), "## メモ\n").unwrap();
    std::fs::write(root.join("notes/t/b.md"), "```\n## メモ\n```\n").unwrap();
    let o = run(&root, &["--check", "--template"], "");
    let text = out(&o);
    assert!(
        !text.lines().any(|l| l.starts_with("notes/t/a.md")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("notes/t/b.md") && l.contains("## メモ")),
        "{text}"
    );
}

#[test]
fn test_check_template_with_a_folder_of_templates() {
    // [stest -> req~cli.check-template~1] 雛形のフォルダ(a と b)→ どちらかに沿うノートの行は無く、沿わないノートには、問題の
    // 少ないほうの雛形の名前を含む行。
    let root = ledger("tpldir", "[new_note]\nbody = \"tpl\"\n");
    std::fs::create_dir_all(root.join("notes/tpl")).unwrap();
    std::fs::write(root.join("notes/tpl/a.md"), "## 一\n## 二\n## 三\n").unwrap();
    std::fs::write(root.join("notes/tpl/b.md"), "## メモ\n").unwrap();
    std::fs::write(root.join("notes/t/a.md"), "## メモ\nx\n").unwrap();
    std::fs::write(root.join("notes/t/n.md"), "## 一\n## 二\n").unwrap();
    let o = run(&root, &["--check", "--template"], "");
    let text = out(&o);
    assert!(
        !text.lines().any(|l| l.starts_with("notes/t/a.md")),
        "{text}"
    );
    assert!(
        text.lines().any(|l| l.starts_with("notes/t/n.md")
            && l.contains("## 三")
            && l.contains("(template a)")),
        "{text}"
    );
    assert!(!text.lines().any(|l| l.starts_with("notes/tpl/")), "{text}");
}

#[test]
fn test_check_template_without_a_template_fails_and_plain_check_is_unchanged() {
    // [stest -> req~cli.check-template~1] 雛形の無い表で `--check --template` → 理由と終了コード 2。雛形のある表で
    // `--template` の無い `--check` → `_body` の行は無い。
    let root = ledger("notpl", "");
    let o = run(&root, &["--check", "--template"], "");
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(!err(&o).trim().is_empty());
    let root = template_ledger("plain");
    let o = run(&root, &["--check"], "");
    assert!(!out(&o).contains("_body"), "{}", out(&o));
}
