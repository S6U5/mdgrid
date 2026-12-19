#![cfg(unix)]
//! 組み込みのスターター `tasks-ai` の、ルーチンの一覧(回を作る印)・日付で始まる名前・親子・今週と今日のページ・
//! 言語の変種の形の同じさを確かめる(specs/requirements/starter.md の starter.tasks-ai-* と starter.lang-same-shape)。
//! 実行ファイルを動かすものは画面を出さない起動(標準出力はパイプ)。印を読むだけのものは starters/ の TOML を直に読む。

use crate::pty;

use pty::TempDir;
use std::path::Path;
use std::process::{Command, Output};

const TODAY: &str = "2026-11-24";

fn run(home: &Path, lang: &str, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mdgrid"));
    c.args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("LANG", lang)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("MDGRID_CONFIG")
        .env("MDGRID_TODAY", TODAY)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_STATE_HOME", home.join("state"));
    c.output().unwrap()
}

fn ok(o: Output, what: &str) -> String {
    assert!(
        o.status.success(),
        "{what}: 終了コード {:?}\n標準出力: {}\n標準エラー: {}",
        o.status.code(),
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// 見本つきの台帳を `<home>/led` に作る。
fn make(home: &Path, lang: &str) -> std::path::PathBuf {
    let led = home.join("led");
    ok(
        run(
            home,
            lang,
            &[
                "led",
                "--init-workspace",
                "--starter",
                "tasks-ai",
                "--with-samples",
            ],
        ),
        "作る",
    );
    led
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn marker(lang: Option<&str>) -> toml::Table {
    let dir = match lang {
        Some(l) => format!("ledger.{l}"),
        None => "ledger".to_string(),
    };
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("starters/tasks-ai")
        .join(dir)
        .join(".mdgrid/workspace.toml");
    std::fs::read_to_string(&p)
        .unwrap()
        .parse::<toml::Table>()
        .unwrap()
}

fn tables(m: &toml::Table) -> &Vec<toml::Value> {
    m["table"].as_array().unwrap()
}

#[test]
fn test_tasks_ai_runs_only_marked_routines() {
    // [stest -> req~starter.tasks-ai-routine-list~1] 回を作るのは make_runs を付けた「毎月の請求」だけ。
    for (lang, name) in [
        ("ja_JP.UTF-8", "毎月の請求"),
        ("en_US.UTF-8", "Monthly invoices"),
    ] {
        let home = TempDir::new("tasks-ai-runs");
        let h = home.path();
        let led = make(h, lang);
        let out = ok(run(h, lang, &["led", "--runs"]), "--runs");
        let made = files(&led.join("Runs"));
        assert_eq!(made.len(), 1, "{lang}: {made:?}\n{out}");
        assert!(
            made[0].ends_with(&format!("_{name}.md")),
            "{lang}: {made:?}"
        );
    }
}

#[test]
fn test_tasks_ai_routine_list_shows_next_date() {
    // [stest -> req~starter.tasks-ai-routine-list~1] ルーチンの最初のタブは、どの行にも次の回の日を出し、毎月の請求(毎月 25日)は 2026-11-25。
    for (lang, table) in [("ja_JP.UTF-8", "ルーチン"), ("en_US.UTF-8", "Routines")] {
        let home = TempDir::new("tasks-ai-next");
        let h = home.path();
        make(h, lang);
        let out = ok(
            run(h, lang, &["led", "--table", table, "--print"]),
            "--print",
        );
        let mut lines = out.lines();
        let head: Vec<&str> = lines.next().unwrap().split(',').collect();
        let next = head
            .iter()
            .position(|c| *c == "次の回" || *c == "Next")
            .unwrap_or_else(|| panic!("{lang}: {out}"));
        let rows: Vec<Vec<&str>> = lines.map(|l| l.split(',').collect()).collect();
        assert_eq!(rows.len(), 3, "{lang}: {out}");
        for r in &rows {
            assert!(r[next].starts_with("2026-1"), "{lang}: 次の回が空\n{out}");
        }
        assert!(
            out.lines()
                .any(|l| l.contains("2026-11-25") && l.contains("both")),
            "{lang}: {out}"
        );
        assert!(
            !head
                .iter()
                .any(|c| c.contains("next_due") || c.contains("次にやる日")),
            "{lang}: {out}"
        );
    }
}

#[test]
fn test_tasks_ai_routine_rules_are_typed_and_readable() {
    // [stest -> req~starter.tasks-ai-routine-list~1] ルーチンの決まりの列は型 `recurrence` で、見本の決まりはどれも読める
    // (`--check` に読めない決まりの行が出ない)。新しいルーチンに読めない決まりを渡すと作らない。
    for (lang, table, bad) in [
        ("ja_JP.UTF-8", "ルーチン", "読めない決まり"),
        ("en_US.UTF-8", "Routines", "unreadable rule"),
    ] {
        let home = TempDir::new("tasks-ai-rule-type");
        let h = home.path();
        let led = make(h, lang);
        let o = run(h, lang, &["led", "--table", table, "--check"]);
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(!out.contains(bad), "{lang}: {out}");
        let o = run(
            h,
            lang,
            &[
                "led",
                "--table",
                table,
                "--new-note",
                "x",
                "--set",
                "recurrence=weekly someday",
            ],
        );
        assert!(!o.status.success(), "{lang}");
        assert!(
            String::from_utf8_lossy(&o.stderr).contains(bad),
            "{lang}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(!led.join("Routines/x.md").exists(), "{lang}");
    }
}

#[test]
fn test_tasks_ai_new_task_name_starts_with_date() {
    // [stest -> req~starter.tasks-ai-dated-names~1] 新しいタスクの名前は今日の日付で始まる。
    let home = TempDir::new("tasks-ai-dated");
    let h = home.path();
    make(h, "ja_JP.UTF-8");
    let out = ok(
        run(
            h,
            "ja_JP.UTF-8",
            &["led", "--table", "タスク", "--new-note", "牛乳を買う"],
        ),
        "--new-note",
    );
    assert!(
        out.trim_end().ends_with("Tasks/20261124_牛乳を買う.md"),
        "{out}"
    );
    assert!(h.join("led/Tasks/20261124_牛乳を買う.md").exists());
}

#[test]
fn test_tasks_ai_parent_and_children() {
    // [utest -> req~starter.tasks-ai-children~1] タスクの表は parent で親子を持ち、親を済にすると子孫も済。親の候補は済んでいないタスク。
    for lang in [None, Some("ja")] {
        let m = marker(lang);
        let t = tables(&m)[0].as_table().unwrap();
        let ch = t["children"].as_table().unwrap();
        assert_eq!(ch["key"].as_str(), Some("parent"), "{lang:?}");
        assert_eq!(ch["on_done"].as_str(), Some("complete"), "{lang:?}");
        let cand = t["rules"]["parent"]["candidates"]["where"]["status"]
            .as_array()
            .unwrap();
        let cand: Vec<&str> = cand.iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(cand, ["todo", "doing", "waiting"], "{lang:?}");
    }
}

#[test]
fn test_tasks_ai_this_week_tab() {
    // [stest -> req~starter.tasks-ai-today~1] 「今週」は期限が 2026-12-01 までで、済んでいない行だけ。
    for (lang, table, view) in [
        ("ja_JP.UTF-8", "タスク", "今週"),
        ("en_US.UTF-8", "Tasks", "This week"),
    ] {
        let home = TempDir::new("tasks-ai-week");
        let h = home.path();
        make(h, lang);
        let out = ok(
            run(
                h,
                lang,
                &["led", "--table", table, "--view", view, "--print"],
            ),
            "--print",
        );
        let mut lines = out.lines();
        let head: Vec<&str> = lines.next().unwrap().split(',').collect();
        let due = head
            .iter()
            .position(|c| *c == "期限" || *c == "Due")
            .unwrap();
        let st = head
            .iter()
            .position(|c| *c == "状態" || *c == "Status")
            .unwrap();
        let rows: Vec<Vec<&str>> = lines.map(|l| l.split(',').collect()).collect();
        assert!(!rows.is_empty(), "{lang}: {out}");
        for r in &rows {
            assert!(
                r[due] <= "2026-12-01" && !r[due].is_empty(),
                "{lang}: {out}"
            );
            assert!(r[st] != "done" && r[st] != "dropped", "{lang}: {out}");
        }
    }
}

#[test]
fn test_tasks_ai_today_page() {
    // [utest -> req~starter.tasks-ai-today~1] ページ「今日」(Today)は、タスクの今週と、ルーチンの回の未完了を並べる。
    for (lang, page, want) in [
        (
            None,
            "Today",
            [("Tasks", "This week"), ("Routine runs", "Open")],
        ),
        (
            Some("ja"),
            "今日",
            [("タスク", "今週"), ("ルーチンの回", "未完了")],
        ),
    ] {
        let m = marker(lang);
        let p = m["page"].as_array().unwrap()[0].as_table().unwrap();
        assert_eq!(p["name"].as_str(), Some(page));
        let got: Vec<(&str, &str)> = p["tables"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t["table"].as_str().unwrap(), t["view"].as_str().unwrap()))
            .collect();
        assert_eq!(got, want, "{lang:?}");
    }
}

/// 名前・見出し・値の名前を外した形(表の数・列のキー・候補・決まり・型を残す)。
fn shape(v: &toml::Value) -> toml::Value {
    const NAMES: [&str; 6] = ["name", "displayName", "labels", "open", "view", "table"];
    match v {
        toml::Value::Table(t) => {
            let mut o = toml::Table::new();
            for (k, x) in t {
                if NAMES.contains(&k.as_str()) {
                    continue;
                }
                o.insert(k.clone(), shape(x));
            }
            toml::Value::Table(o)
        }
        toml::Value::Array(a) => toml::Value::Array(a.iter().map(shape).collect()),
        toml::Value::String(s) => {
            // 言語で名前の変わる計算の列(担当・Owner)を指す値は、1つの名前に寄せて比べる。
            toml::Value::String(s.replace("formula.担当", "formula.Owner"))
        }
        x => x.clone(),
    }
}

#[test]
fn test_tasks_ai_language_variants_have_same_shape() {
    // [utest -> req~starter.lang-same-shape~1] ledger と ledger.ja は、名前・見出し・labels を除くと同じ。
    let mut en = toml::Value::Table(marker(None));
    let mut ja = toml::Value::Table(marker(Some("ja")));
    // 計算の列の名前(Owner・担当)は言語で違ってよいので、キーをそろえる。
    for v in [&mut en, &mut ja] {
        if let Some(ts) = v.get_mut("table").and_then(|t| t.as_array_mut()) {
            for t in ts {
                if let Some(f) = t
                    .get_mut("base")
                    .and_then(|b| b.get_mut("formulas"))
                    .and_then(|f| f.as_table_mut())
                {
                    if let Some(x) = f.remove("担当") {
                        f.insert("Owner".into(), x);
                    }
                }
            }
        }
    }
    let (a, b) = (shape(&en), shape(&ja));
    // 計算の列の中の文は言語で変わる(見せる文)ので、式の中の文字は比べない。
    let strip = |v: &toml::Value| -> toml::Value {
        let mut v = v.clone();
        if let Some(ts) = v.get_mut("table").and_then(|t| t.as_array_mut()) {
            for t in ts {
                if let Some(f) = t
                    .get_mut("base")
                    .and_then(|b| b.get_mut("formulas"))
                    .and_then(|f| f.as_table_mut())
                {
                    if f.contains_key("Owner") {
                        f.insert("Owner".into(), toml::Value::String(String::new()));
                    }
                }
            }
        }
        v
    };
    assert_eq!(strip(&a), strip(&b), "ledger と ledger.ja の形が違う");
}
