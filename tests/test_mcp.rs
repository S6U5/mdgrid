//! [ai.mcp-server][ai.mcp-tools][ai.mcp-update][ai.mcp-places] `mdgrid <台帳> --mcp`: 標準入出力の MCP(JSON-RPC 2.0、1行1メッセージ)。
//! 本物の実行ファイルに要求を書き、答えの行を読む。

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const A: &str = "---\nstatus: todo\ndue: 2026-12-01\n---\nbody a\n";

/// 台帳の根 `notes/`(印に表 `t` と `table_extra`)と、表のノート `notes/t/a.md`。
fn ledger(name: &str, table_extra: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("mdgrid-mcp-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(root.join("notes/.mdgrid")).unwrap();
    std::fs::create_dir_all(root.join("notes/t")).unwrap();
    std::fs::write(
        root.join("notes/.mdgrid/workspace.toml"),
        format!("[[table]]\nname = \"T\"\npath = \"t\"\n{table_extra}"),
    )
    .unwrap();
    std::fs::write(root.join("notes/t/a.md"), A).unwrap();
    root
}

struct Server {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Server {
    fn start(root: &Path) -> Server {
        Server::start_in(root, root, &["notes/t", "--mcp"])
    }

    /// `cwd` のフォルダで、`args` を渡して起動する(設定の置き場は `root/cfg`)。
    fn start_in(root: &Path, cwd: &Path, args: &[&str]) -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_mdgrid"))
            .current_dir(cwd)
            .args(args)
            .env("XDG_CONFIG_HOME", root.join("cfg"))
            .env("XDG_STATE_HOME", root.join("state"))
            .env("LANG", "en_US.UTF-8")
            .env("MDGRID_TODAY", "2026-12-18")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env_remove("MDGRID_CONFIG")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Server {
            child,
            input,
            output,
            next: 1,
        }
    }

    /// 要求を1つ送り、同じ id の答えを返す(届くまで読む。読めなければ Null)。
    fn call(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
        let id = self.next;
        self.next += 1;
        let msg =
            serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let Some(input) = self.input.as_mut() else {
            return serde_json::Value::Null;
        };
        if writeln!(input, "{msg}")
            .and_then(|()| input.flush())
            .is_err()
        {
            return serde_json::Value::Null;
        }
        let mut line = String::new();
        loop {
            line.clear();
            if self.output.read_line(&mut line).unwrap_or(0) == 0 {
                return serde_json::Value::Null;
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
                continue;
            };
            if v["id"] == id {
                return v;
            }
        }
    }

    fn tool(&mut self, name: &str, args: serde_json::Value) -> serde_json::Value {
        self.call(
            "tools/call",
            serde_json::json!({"name": name, "arguments": args}),
        )
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn init(s: &mut Server) -> serde_json::Value {
    s.call(
        "initialize",
        serde_json::json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}),
    )
}

/// 道具の答えの文(content の最初の text)。
fn text(v: &serde_json::Value) -> String {
    v["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn test_mcp_initialize_and_unknown_method() {
    // [stest -> req~ai.mcp-server~1] initialize → serverInfo.name が mdgrid で capabilities.tools がある。知らないメソッド → -32601 を
    // 返し、続けて次の要求(ping)に答える。
    let root = ledger("init", "");
    let mut s = Server::start(&root);
    let r = init(&mut s);
    assert_eq!(r["result"]["serverInfo"]["name"], "mdgrid", "{r}");
    assert!(r["result"]["capabilities"]["tools"].is_object(), "{r}");
    let r = s.call("no/such", serde_json::json!({}));
    assert_eq!(r["error"]["code"], -32601, "{r}");
    let r = s.call("ping", serde_json::json!({}));
    assert!(r["result"].is_object(), "{r}");
}

#[test]
fn test_mcp_exits_when_input_closes() {
    // [stest -> req~ai.mcp-server~1] 標準入力を閉じる → 終了コード 0 で終わる。
    let root = ledger("eof", "");
    let mut s = Server::start(&root);
    let r = init(&mut s);
    assert_eq!(r["result"]["serverInfo"]["name"], "mdgrid", "{r}");
    s.input.take();
    let mut code = None;
    for _ in 0..100 {
        if let Ok(Some(st)) = s.child.try_wait() {
            code = st.code();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(code, Some(0));
}

#[test]
fn test_mcp_lists_seven_tools_with_schemas() {
    // [stest -> req~ai.mcp-tools~2] tools/list → tables・describe・query・count・check・update・create の7つが、入力の JSON Schema つきで並ぶ。
    let root = ledger("list", "");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.call("tools/list", serde_json::json!({}));
    let tools = r["result"]["tools"].as_array().cloned().unwrap_or_default();
    let mut names: Vec<String> = tools
        .iter()
        .map(|t| t["name"].as_str().unwrap_or_default().to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["check", "count", "create", "describe", "query", "tables", "update"],
        "{r}"
    );
    assert!(
        tools.iter().all(|t| t["inputSchema"]["type"] == "object"),
        "{r}"
    );
}

#[test]
fn test_mcp_query_returns_rows_with_rev() {
    // [stest -> req~ai.mcp-tools~2] query を filter つきで呼ぶ → 答えの文に、そのノートの path・status・_rev を持つ JSON の行。
    let root = ledger("query", "");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({"filter": "status == \"todo\""}));
    let rows: serde_json::Value = serde_json::from_str(&text(&r)).unwrap_or_default();
    let row = &rows[0];
    assert_eq!(row["status"], "todo", "{r}");
    assert!(
        row["path"].as_str().is_some_and(|p| p.ends_with("a.md")),
        "{r}"
    );
    assert!(row["_rev"].as_str().is_some_and(|x| !x.is_empty()), "{r}");
}

#[test]
fn test_mcp_unknown_table_is_an_error() {
    // [stest -> req~ai.mcp-tools~2] query の table に台帳に無い表の名前 → isError が真で、ある表の名前(T)を並べた理由。
    let root = ledger("notable", "");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({"table": "無い表"}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(text(&r).contains('T'), "{r}");
}

#[test]
fn test_mcp_update_writes_allowed_and_proposes_the_rest() {
    // [stest -> req~ai.mcp-update~1] `[table.ai] write = ["status"]` → update で status は書き、due は案。答えに数。
    let root = ledger("update", "[table.ai]\nwrite = [\"status\"]\n");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({}));
    let rows: serde_json::Value = serde_json::from_str(&text(&r)).unwrap_or_default();
    let (path, rev) = (rows[0]["path"].clone(), rows[0]["_rev"].clone());
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "見直す", "changes": [{"path": path, "_rev": rev, "status": "done", "due": "2026-12-20"}]}),
    );
    assert_ne!(r["result"]["isError"], true, "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        A.replace("todo", "done")
    );
    let n = std::fs::read_dir(root.join("notes/.mdgrid/proposals")).map_or(0, Iterator::count);
    assert_eq!(n, 1, "{r}");
    assert!(text(&r).contains('1'), "{r}");
}

#[test]
fn test_mcp_update_refuses_stale_rows() {
    // [stest -> req~ai.mcp-update~1] query のあとに外で due を直した → update は isError が真で、何も書かず案も置かない。
    let root = ledger("stale", "[table.ai]\nwrite = [\"status\"]\n");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({}));
    let rows: serde_json::Value = serde_json::from_str(&text(&r)).unwrap_or_default();
    let (path, rev) = (rows[0]["path"].clone(), rows[0]["_rev"].clone());
    let outside = A.replace("2026-12-01", "2026-12-05");
    std::fs::write(root.join("notes/t/a.md"), &outside).unwrap();
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "x", "changes": [{"path": path, "_rev": rev, "status": "done"}]}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        outside
    );
    assert!(!root.join("notes/.mdgrid/proposals").exists());
}

/// 登録した表2つ: 「タスク」(分類「仕事」。`notes/t`)と「読書」(`books`。`title: Dune` のノート)。
fn registered(name: &str, table_extra: &str) -> PathBuf {
    let root = ledger(name, table_extra);
    std::fs::create_dir_all(root.join("books")).unwrap();
    std::fs::write(root.join("books/dune.md"), "---\ntitle: Dune\n---\n").unwrap();
    std::fs::create_dir_all(root.join("cfg/mdgrid")).unwrap();
    let toml_path = |p: PathBuf| p.to_string_lossy().replace('\\', "/");
    std::fs::write(
        root.join("cfg/mdgrid/places.toml"),
        format!(
            "[[place]]\nname = \"タスク\"\ngroup = \"仕事\"\npath = \"{}\"\n\n[[place]]\nname = \"読書\"\npath = \"{}\"\n",
            toml_path(root.join("notes/t")),
            toml_path(root.join("books")),
        ),
    )
    .unwrap();
    root
}

#[test]
fn test_mcp_places_tables_lists_registered_tables() {
    // [stest -> req~ai.mcp-places~1] パスを渡さない --mcp は、tables で登録の名前と分類を並べる。
    let root = registered("places-tables", "");
    let mut s = Server::start_in(&root, &root, &["--mcp"]);
    init(&mut s);
    let r = s.tool("tables", serde_json::json!({}));
    let rows: Vec<serde_json::Value> = serde_json::from_str(&text(&r)).unwrap_or_default();
    let tasks = rows.iter().find(|t| t["name"] == "タスク");
    assert_eq!(
        tasks.map(|t| t["group"].clone()),
        Some("仕事".into()),
        "{r}"
    );
    assert!(rows.iter().any(|t| t["name"] == "読書"), "{r}");
}

#[test]
fn test_mcp_places_query_opens_the_registered_path() {
    // [stest -> req~ai.mcp-places~1] query の table に登録の名前「読書」→ その登録のフォルダのノートだけが返る。
    let root = registered("places-query", "");
    let mut s = Server::start_in(&root, &root, &["--mcp"]);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({"table": "読書"}));
    let rows: Vec<serde_json::Value> = serde_json::from_str(&text(&r)).unwrap_or_default();
    assert_eq!(rows.len(), 1, "{r}");
    assert_eq!(rows[0]["title"], "Dune", "{r}");
}

#[test]
fn test_mcp_places_unknown_name_is_an_error() {
    // [stest -> req~ai.mcp-places~1] 登録に無い名前は、isError で登録してある名前を並べる。
    let root = registered("places-unknown", "");
    let mut s = Server::start_in(&root, &root, &["--mcp"]);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({"table": "無い表"}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(
        text(&r).contains("タスク") && text(&r).contains("読書"),
        "{r}"
    );
}

#[test]
fn test_mcp_places_missing_table_is_an_error() {
    // [stest -> req~ai.mcp-places~1] table なしの query は、isError で table が要ることと登録の名前を並べる。
    let root = registered("places-notable", "");
    let mut s = Server::start_in(&root, &root, &["--mcp"]);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    let t = text(&r);
    assert!(
        t.contains("table") && t.contains("タスク") && t.contains("読書"),
        "{r}"
    );
}

#[test]
fn test_mcp_places_update_follows_the_ledger_of_the_place() {
    // [stest -> req~ai.mcp-places~1] 登録の表への update は、その台帳の ai.write の列だけを書き、ほかは案にする。
    let root = registered("places-update", "[table.ai]\nwrite = [\"status\"]\n");
    let mut s = Server::start_in(&root, &root, &["--mcp"]);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({"table": "タスク"}));
    let rows: serde_json::Value = serde_json::from_str(&text(&r)).unwrap_or_default();
    let (path, rev) = (rows[0]["path"].clone(), rows[0]["_rev"].clone());
    let r = s.tool(
        "update",
        serde_json::json!({"table": "タスク", "reason": "見直す", "changes": [{"path": path, "_rev": rev, "status": "done", "due": "2026-12-20"}]}),
    );
    assert_ne!(r["result"]["isError"], true, "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        A.replace("todo", "done")
    );
    let n = std::fs::read_dir(root.join("notes/.mdgrid/proposals")).map_or(0, Iterator::count);
    assert_eq!(n, 1, "{r}");
}

#[test]
fn test_mcp_without_places_opens_the_current_folder() {
    // [stest -> req~ai.mcp-places~1] 登録が無ければ、パスを渡さない --mcp は今までどおり今のフォルダの表を並べる。
    let root = ledger("places-none", "");
    let mut s = Server::start_in(&root, &root.join("notes/t"), &["--mcp"]);
    init(&mut s);
    let r = s.tool("tables", serde_json::json!({}));
    let rows: Vec<serde_json::Value> = serde_json::from_str(&text(&r)).unwrap_or_default();
    assert_eq!(rows.len(), 1, "{r}");
    assert_eq!(rows[0]["name"], "T", "{r}");
}

// ---- create(ai.mcp-create)と、作る前に読む決まり(ai.mcp-describe-rules) ----

/// 新しいノートの決まり(名前の頭に今日・status を前もって入れる)と、列の型のある表。
const NEW_NOTE: &str = "[table.types]\ndue = \"date\"\ntags = \"list\"\n\n[table.new_note]\nname = \"{date:YYYYMMDD}_\"\nname_head = \"hide\"\n\n[table.new_note.set]\nstatus = \"todo\"\n";

#[test]
fn test_mcp_create_makes_a_note_by_the_table_settings() {
    // [stest -> req~ai.mcp-create~1] create に name と values → 表の新しいノートの決まりで1つ作り、1行目にパス。
    let root = ledger("create", NEW_NOTE);
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"name": "牛乳を買う", "values": {"due": "2026-12-20", "tags": ["家", "買い物"]}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let t = text(&r);
    let first = t.lines().next().unwrap_or_default();
    assert!(first.ends_with("20261218_牛乳を買う.md"), "{t}");
    let note = std::fs::read_to_string(root.join("notes/t/20261218_牛乳を買う.md")).unwrap();
    assert!(note.contains("status: todo"), "{note}");
    assert!(note.contains("due: 2026-12-20"), "{note}");
    assert!(note.contains("- 家") && note.contains("- 買い物"), "{note}");

    // 同じ名前でもう一度 → 誤りで、前のノートは変わらない。
    let again = s.tool("create", serde_json::json!({"name": "牛乳を買う"}));
    assert_eq!(again["result"]["isError"], true, "{again}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/20261218_牛乳を買う.md")).unwrap(),
        note
    );
}

#[test]
fn test_mcp_create_refuses_a_wrong_type_and_a_missing_name() {
    // [stest -> req~ai.mcp-create~1] 型に合わない値 → 誤りで作らない。name なし → 誤り。
    let root = ledger("create-bad", NEW_NOTE);
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"name": "x", "values": {"due": "そのうち"}}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(text(&r).contains("due"), "{r}");
    let r = s.tool(
        "create",
        serde_json::json!({"values": {"due": "2026-12-20"}}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(text(&r).contains("name"), "{r}");
    // 表のフォルダには、初めのノートだけ。
    let names: Vec<_> = std::fs::read_dir(root.join("notes/t"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["a.md"], "{names:?}");
}

#[test]
fn test_mcp_create_reports_a_value_outside_the_allowed_values() {
    // [stest -> req~ai.mcp-create~1] 候補に無い値 → ノートはでき、答えに、そのノートの status の問題の行。
    let root = ledger(
        "create-rule",
        "[table.rules.status]\nvalues = [\"todo\", \"done\"]\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"name": "y", "values": {"status": "いつか"}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(root.join("notes/t/y.md").exists());
    let t = text(&r);
    assert!(
        t.lines()
            .skip(1)
            .any(|l| l.contains("y.md:") && l.contains("status")),
        "{t}"
    );
}

#[test]
fn test_mcp_places_create_goes_to_the_ledger_of_the_place() {
    // [stest -> req~ai.mcp-create~1] 登録の表「タスク」への create は、その登録のフォルダにノートを作る。
    let root = registered("places-create", "");
    let mut s = Server::start_in(&root, &root, &["--mcp"]);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"table": "タスク", "name": "z"}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(root.join("notes/t/z.md").exists(), "{r}");
    assert!(!root.join("books/z.md").exists());
}

#[test]
fn test_mcp_describe_has_types_rules_and_new_note() {
    // [stest -> req~ai.mcp-describe-rules~1] describe の TOML に、列の型・値の決まり・新しいノートの決まり。create の説明に describe。
    let root = ledger(
        "describe-rules",
        "[table.types]\ndue = \"date\"\n\n[table.rules.status]\nvalues = [\"todo\", \"done\"]\n\n[table.new_note]\nrequired = [\"due\"]\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("describe", serde_json::json!({}));
    assert_eq!(r["result"]["isError"], false, "{r}");
    let conf: toml::Value = toml::from_str(&text(&r)).unwrap_or_else(|e| panic!("{e}: {r}"));
    assert_eq!(conf["types"]["due"].as_str(), Some("date"), "{conf}");
    let values: Vec<&str> = conf["rules"]["status"]["values"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(toml::Value::as_str)
        .collect();
    assert_eq!(values, ["todo", "done"]);
    let required: Vec<&str> = conf["new_note"]["required"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(toml::Value::as_str)
        .collect();
    assert_eq!(required, ["due"]);

    let l = s.call("tools/list", serde_json::json!({}));
    let create = l["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "create")
        .cloned()
        .unwrap();
    assert!(
        create["description"]
            .as_str()
            .unwrap_or_default()
            .contains("describe"),
        "{create}"
    );
}

#[test]
fn test_mcp_describe_starts_with_a_summary_for_create_and_update() {
    // [stest -> req~ai.mcp-describe-rules~1] describe の頭に、前もって入る値・必須の列・列の型・候補の値・直に書ける列のまとめ(# の行)。全体は TOML。
    let root = ledger(
        "describe-summary",
        "[table.types]\ndue = \"date\"\n\n[table.rules.status]\nvalues = [\"todo\", \"done\"]\n\n[table.new_note]\nrequired = [\"due\"]\n\n[table.new_note.set]\nstatus = \"todo\"\n\n[table.ai]\nwrite = [\"status\"]\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("describe", serde_json::json!({}));
    assert_eq!(r["result"]["isError"], false, "{r}");
    let t = text(&r);
    assert!(toml::from_str::<toml::Value>(&t).is_ok(), "{t}");
    // 頭から続く # の行がまとめ(空の行で終わる)。
    let head: Vec<&str> = t.lines().take_while(|l| l.starts_with('#')).collect();
    let has = |a: &str, b: &str| head.iter().any(|l| l.contains(a) && l.contains(b));
    assert!(has("fills", "status = todo"), "{head:?}");
    assert!(has("needs a value", "due"), "{head:?}");
    assert!(has("Column types", "due (date)"), "{head:?}");
    assert!(has("only these values", "status (todo | done)"), "{head:?}");
    assert!(has("ai.write", "status"), "{head:?}");
}

#[test]
fn test_mcp_update_fills_the_follow_up_value_of_then() {
    // [stest -> req~ai.then-on-write~1] 今日が 2026-12-18(この試験の起動)、`then` の done = { done_at = "{date}" } → update で
    // status を done にすると、done_at も今日になる。
    let root = ledger(
        "then",
        "[table.types]\ndone_at = \"date\"\n\n[table.rules.status.then]\ndone = { done_at = \"{date}\" }\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    let q = s.tool("query", serde_json::json!({}));
    let rows: Vec<serde_json::Value> = serde_json::from_str(&text(&q)).unwrap();
    let (path, rev) = (rows[0]["path"].clone(), rows[0]["_rev"].clone());
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "完了にする", "changes": [{"path": path, "_rev": rev, "status": "done"}]}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let note = std::fs::read_to_string(root.join("notes/t/a.md")).unwrap();
    assert!(note.contains("status: done"), "{note}");
    assert!(note.contains("done_at: 2026-12-18"), "{note}");
}
