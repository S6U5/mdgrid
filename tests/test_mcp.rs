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
        // 標準入力を閉じると、口は自分で終わる(ai.mcp-server)。少し待っても終わらなければ止める。
        drop(self.input.take());
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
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
fn test_mcp_lists_eight_tools_with_schemas() {
    // [stest -> req~ai.mcp-tools~3] tools/list → tables・describe・query・count・check・update・create・edit_body の8つが、入力の JSON Schema つきで並ぶ。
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
        [
            "check",
            "count",
            "create",
            "describe",
            "edit_body",
            "query",
            "tables",
            "update"
        ],
        "{r}"
    );
    assert!(
        tools.iter().all(|t| t["inputSchema"]["type"] == "object"),
        "{r}"
    );
}

#[test]
fn test_mcp_query_returns_rows_with_rev() {
    // [stest -> req~ai.mcp-tools~3] query を filter つきで呼ぶ → 答えの文に、そのノートの path・status・_rev を持つ JSON の行。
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
    // [stest -> req~ai.mcp-tools~3] query の table に台帳に無い表の名前 → isError が真で、ある表の名前(T)を並べた理由。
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

/// 台帳の根 `notes/`: 印に中身を書いた `.base` の表 `Tasks`(ビュー Open・Done、見出しの名前 Due・Status、
/// status の候補 todo・done)と、ノート `notes/Tasks/a.md`(todo)・`b.md`(done)。
fn base_ledger(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("mdgrid-mcp-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(root.join("notes/.mdgrid")).unwrap();
    std::fs::create_dir_all(root.join("notes/Tasks")).unwrap();
    std::fs::write(
        root.join("notes/.mdgrid/workspace.toml"),
        r#"open = "Tasks"

[types]
due = "date"

[rules.status]
values = ["todo", "done"]

[new_note]
folder = "Tasks"

[[table]]
name = "Tasks"

[table.base]
filters = { and = ['file.inFolder("Tasks")'] }

[table.base.properties]
"note.status" = { displayName = "Status" }
"note.due" = { displayName = "Due" }
"note.done_at" = { displayName = "Done" }

[[table.base.views]]
type = "table"
name = "Open"
filters = 'status != "done"'
order = ["status", "due"]

[[table.base.views]]
type = "table"
name = "Done"
filters = 'status == "done"'
order = ["status", "due"]
"#,
    )
    .unwrap();
    std::fs::write(root.join("notes/Tasks/a.md"), A).unwrap();
    std::fs::write(
        root.join("notes/Tasks/b.md"),
        "---\nstatus: done\ndue: 2026-12-02\n---\n",
    )
    .unwrap();
    root
}

#[test]
fn test_mcp_tables_lists_the_views_and_the_default_view() {
    // [stest -> req~ai.mcp-views-shown~1] ビュー Open・Done の表 → tables の views が Open・Done、view が Open。
    let root = base_ledger("views-tables");
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let r = s.tool("tables", serde_json::json!({}));
    let rows: serde_json::Value = serde_json::from_str(&text(&r)).unwrap();
    assert_eq!(
        rows[0]["views"],
        serde_json::json!(["Open", "Done"]),
        "{rows}"
    );
    assert_eq!(rows[0]["view"], "Open", "{rows}");
}

#[test]
fn test_mcp_describe_summary_has_the_views_and_the_column_names() {
    // [stest -> req~ai.mcp-views-shown~1] describe の頭の # の行に、ビュー Open とその絞り込み、ビュー Done、列 due と見出し Due。全体は TOML。
    let root = base_ledger("views-describe");
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let t = text(&s.tool("describe", serde_json::json!({})));
    let head: String = t
        .lines()
        .take_while(|l| l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        head.contains("Open (only rows where status != \"done\")"),
        "{head}"
    );
    assert!(head.contains("Done ("), "{head}");
    assert!(head.contains("due (shown as Due)"), "{head}");
    assert!(toml::from_str::<toml::Value>(&t).is_ok(), "{t}");
}

#[test]
fn test_mcp_query_without_a_view_says_which_view_it_read() {
    // [stest -> req~ai.mcp-views-shown~1] ビューなしの query → JSON の行のあとに、Open・その絞り込み・ほかのビュー Done の行。
    // `{"view": "Done"}` の query → JSON の行だけ。
    let root = base_ledger("views-query");
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let t = text(&s.tool("query", serde_json::json!({})));
    let mut lines = t.lines();
    let rows: Vec<serde_json::Value> = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(rows.len(), 1, "{t}");
    let note = lines.next().unwrap_or_default();
    assert!(note.contains("Open"), "{t}");
    assert!(note.contains("status != \"done\""), "{t}");
    assert!(note.contains("Done"), "{t}");
    let t = text(&s.tool("query", serde_json::json!({"view": "Done"})));
    assert_eq!(t.lines().count(), 1, "{t}");
    let rows: Vec<serde_json::Value> = serde_json::from_str(&t).unwrap();
    assert_eq!(rows.len(), 1, "{t}");
}

#[test]
fn test_mcp_update_reports_a_value_outside_the_allowed_values() {
    // [stest -> req~ai.mcp-update-warns~1] update で status を finished → 書いて、答えにそのノートの status の問題の行。
    // done にする → 答えはパスと数だけ。
    let root = base_ledger("update-warns");
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let rows: Vec<serde_json::Value> = serde_json::from_str(
        text(&s.tool("query", serde_json::json!({})))
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    let path = rows[0]["path"].as_str().unwrap().to_string();
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "r", "changes": [{"path": path, "status": "finished"}]}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let note = std::fs::read_to_string(root.join("notes/Tasks/a.md")).unwrap();
    assert!(note.contains("status: finished"), "{note}");
    let t = text(&r);
    assert!(
        t.lines()
            .any(|l| l.contains("a.md:") && l.contains("status")),
        "{t}"
    );
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "r", "changes": [{"path": path, "status": "done"}]}),
    );
    let t = text(&r);
    assert_eq!(t.lines().count(), 2, "{t}");
    assert!(!t.contains("a.md:"), "{t}");
}

#[test]
fn test_mcp_create_takes_the_shown_name_of_a_column() {
    // [stest -> req~ai.mcp-create-columns~1] create に見出しの名前 Due → ノートに due: 2026-12-30、キー Due は無い。
    let root = base_ledger("create-shown");
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"name": "x", "values": {"Due": "2026-12-30"}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let note = std::fs::read_to_string(root.join("notes/Tasks/x.md")).unwrap();
    assert!(note.contains("due: 2026-12-30"), "{note}");
    assert!(!note.contains("Due"), "{note}");
}

#[test]
fn test_mcp_create_names_a_column_the_table_does_not_have() {
    // [stest -> req~ai.mcp-create-columns~1] create に表に無い列 deadline → ノートはでき、答えに deadline と表の列 due の行。
    let root = base_ledger("create-unknown");
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"name": "y", "values": {"deadline": "2026-12-30"}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(root.join("notes/Tasks/y.md").exists());
    let t = text(&r);
    assert!(
        t.lines()
            .skip(1)
            .any(|l| l.contains("deadline") && l.contains("due")),
        "{t}"
    );
}

#[test]
fn test_mcp_create_puts_the_note_in_the_folder_of_a_folder_table() {
    // [stest -> req~ai.mcp-create-in-table~1] folder の無いフォルダの表 T に create → notes/t/x.md(notes/x.md でなく)、
    // status: todo。続く query にその行。
    let root = ledger(
        "create-in-table",
        "[table.new_note.set]\nstatus = \"todo\"\n",
    );
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let r = s.tool("create", serde_json::json!({"table": "T", "name": "x"}));
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(!root.join("notes/x.md").exists(), "{r}");
    let note = std::fs::read_to_string(root.join("notes/t/x.md")).unwrap();
    assert!(note.contains("status: todo"), "{note}");
    let t = text(&s.tool("query", serde_json::json!({"table": "T"})));
    assert!(t.contains("x.md"), "{t}");
}

/// 1行をそのまま送り、答えの1行を読む(JSON として読めない行を送る試験のため)。
fn raw(s: &mut Server, line: &str) -> serde_json::Value {
    let input = s.input.as_mut().unwrap();
    writeln!(input, "{line}").unwrap();
    input.flush().unwrap();
    let mut out = String::new();
    s.output.read_line(&mut out).unwrap();
    serde_json::from_str(&out).unwrap()
}

#[test]
fn test_mcp_bad_lines_and_unknown_tool() {
    // [ai.mcp-server] JSON でない行 → -32700 で、口は生きたまま次の要求に答える。空の行は飛ばす。知らない道具 → -32602。
    let root = ledger("bad-lines", "");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = raw(&mut s, "{not json");
    assert_eq!(r["error"]["code"], -32700, "{r}");
    writeln!(s.input.as_mut().unwrap()).unwrap();
    // UTF-8 でない行も -32700 で、口は生きたまま。
    s.input.as_mut().unwrap().write_all(b"\xff\xfe\n").unwrap();
    s.input.as_mut().unwrap().flush().unwrap();
    let mut out = String::new();
    s.output.read_line(&mut out).unwrap();
    let r: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(r["error"]["code"], -32700, "{r}");
    let r = s.tool("nosuch", serde_json::json!({}));
    assert_eq!(r["error"]["code"], -32602, "{r}");
    let r = s.tool("count", serde_json::json!({}));
    assert_eq!(text(&r), "1", "{r}");
}

#[test]
fn test_mcp_update_needs_a_reason_and_changes() {
    // [ai.mcp-update] reason が無い・空、changes が無い・並びでない → 誤りで、ノートは変わらない。
    let root = ledger("update-args", "");
    let mut s = Server::start(&root);
    init(&mut s);
    for args in [
        serde_json::json!({"changes": []}),
        serde_json::json!({"reason": "  ", "changes": []}),
        serde_json::json!({"reason": "r"}),
        serde_json::json!({"reason": "r", "changes": {"path": "a.md"}}),
    ] {
        let r = s.tool("update", args.clone());
        assert_eq!(r["result"]["isError"], true, "{args} → {r}");
    }
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        A
    );
}

#[test]
fn test_mcp_update_the_same_value_and_an_unknown_path() {
    // [ai.mcp-update] 今と同じ値 → 何も書かない(誤りでない)。台帳に無いパス・台帳の外のパス → 誤りで何も書かない。
    let root = ledger("update-noop", "");
    std::fs::write(root.join("outside.md"), A).unwrap();
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "r", "changes": [{"path": "notes/t/a.md", "status": "todo"}]}),
    );
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        A,
        "{r}"
    );
    for path in [
        "notes/t/nosuch.md",
        "outside.md",
        "notes/t/../../outside.md",
    ] {
        let r = s.tool(
            "update",
            serde_json::json!({"reason": "r", "changes": [{"path": path, "status": "done"}]}),
        );
        assert_eq!(r["result"]["isError"], true, "{path} → {r}");
    }
    assert_eq!(std::fs::read_to_string(root.join("outside.md")).unwrap(), A);
}

#[test]
fn test_mcp_update_two_notes_one_bad_writes_nothing() {
    // [ai.mcp-update] 2つのノートの直しの片方が型に合わない → 誤りで、どちらも書かない。
    let root = ledger("update-atomic", "[table.types]\ndue = \"date\"\n");
    std::fs::write(root.join("notes/t/b.md"), A).unwrap();
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "r", "changes": [
            {"path": "notes/t/a.md", "status": "done"},
            {"path": "notes/t/b.md", "due": "来週"},
        ]}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        A
    );
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/b.md")).unwrap(),
        A
    );
}

#[test]
fn test_mcp_update_writes_lists_numbers_and_empties() {
    // [ai.mcp-update] リストの列に並び → リストで書く。数 → 数で書く。null → 値を空にする。
    let root = ledger(
        "update-kinds",
        "[table.types]\ntags = \"list\"\nn = \"number\"\n",
    );
    std::fs::write(
        root.join("notes/t/a.md"),
        "---\nstatus: todo\ndue: 2026-12-01\ntags: [x]\nn: 1\n---\n",
    )
    .unwrap();
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "r", "changes": [
            {"path": "notes/t/a.md", "tags": ["home", "shop"], "n": 5, "due": null},
        ]}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let rows: Vec<serde_json::Value> = serde_json::from_str(
        text(&s.tool("query", serde_json::json!({})))
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        rows[0]["tags"],
        serde_json::json!(["home", "shop"]),
        "{rows:?}"
    );
    assert_eq!(rows[0]["n"], 5, "{rows:?}");
    assert!(rows[0]["due"].is_null(), "{rows:?}");
}

#[test]
fn test_mcp_create_value_shapes() {
    // [ai.mcp-create] values がオブジェクトでない・値が入れ子 → 誤りで作らない。null の値は飛ばす。数と真偽は値として入る。
    let root = ledger(
        "create-shapes",
        "[table.types]\ncount = \"number\"\nok = \"checkbox\"\ntags = \"list\"\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    for values in [
        serde_json::json!(["a"]),
        serde_json::json!("a=b"),
        serde_json::json!({"k": {"x": 1}}),
    ] {
        let r = s.tool(
            "create",
            serde_json::json!({"name": "bad", "values": values}),
        );
        assert_eq!(r["result"]["isError"], true, "{values} → {r}");
    }
    assert!(!root.join("notes/t/bad.md").exists());
    let r = s.tool(
        "create",
        serde_json::json!({"name": "ok", "values": {"count": 3, "ok": true, "tags": ["a", "b"], "skip": null}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let note = std::fs::read_to_string(root.join("notes/t/ok.md")).unwrap();
    assert!(note.contains("count: 3"), "{note}");
    assert!(note.contains("ok: true"), "{note}");
    assert!(note.contains("- a") && note.contains("- b"), "{note}");
    assert!(!note.contains("skip"), "{note}");
}

#[test]
fn test_mcp_create_values_with_marks_are_kept_as_text() {
    // [ai.mcp-create] 値の中の `=`・`,`・`:`・`#`・先頭の `-` は、そのまま1つの文字の値として入る(引数や YAML として読まれない)。
    let root = ledger("create-marks", "");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"name": "m", "values": {"a": "x=y", "b": "--yes", "c": "k: v # c", "d": "one, two"}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let rows: Vec<serde_json::Value> = serde_json::from_str(
        text(&s.tool("query", serde_json::json!({"filter": "a == \"x=y\""})))
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["a"], "x=y", "{rows:?}");
    assert_eq!(rows[0]["b"], "--yes", "{rows:?}");
    assert_eq!(rows[0]["c"], "k: v # c", "{rows:?}");
    assert_eq!(rows[0]["d"], "one, two", "{rows:?}");
}

#[test]
fn test_mcp_create_key_wins_over_the_shown_name() {
    // [ai.mcp-create-columns] 同じ列をキー due と見出し Due の両方で渡す → キーで渡した値が入り、Due のキーはできない。
    let root = base_ledger("create-both");
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"name": "x", "values": {"Due": "2026-12-30", "due": "2026-12-25"}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let note = std::fs::read_to_string(root.join("notes/Tasks/x.md")).unwrap();
    assert!(note.contains("due: 2026-12-25"), "{note}");
    assert!(
        !note.contains("Due") && !note.contains("2026-12-30"),
        "{note}"
    );
}

#[test]
fn test_mcp_query_limit_filters_and_sorts() {
    // [ai.mcp-tools] limit より行が多い → limit 行と、全部の数を言う行。filter・sort は並びでも渡せる。知らないビュー → 誤りでビューの名前。
    let root = base_ledger("query-args");
    for (name, due) in [("c", "2026-12-05"), ("d", "2026-12-03")] {
        std::fs::write(
            root.join(format!("notes/Tasks/{name}.md")),
            format!("---\nstatus: todo\ndue: {due}\n---\n"),
        )
        .unwrap();
    }
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let t = text(&s.tool(
        "query",
        serde_json::json!({"limit": 2, "sort": ["due:desc"]}),
    ));
    let rows: Vec<serde_json::Value> = serde_json::from_str(t.lines().next().unwrap()).unwrap();
    assert_eq!(rows.len(), 2, "{t}");
    assert_eq!(rows[0]["Due"], "2026-12-05", "{t}");
    assert!(t.lines().nth(1).unwrap().contains("2 of 3"), "{t}");
    let t = text(&s.tool(
        "query",
        serde_json::json!({"filter": ["status == \"todo\"", "due > \"2026-12-02\""], "sort": "due"}),
    ));
    let rows: Vec<serde_json::Value> = serde_json::from_str(t.lines().next().unwrap()).unwrap();
    assert_eq!(rows.len(), 2, "{t}");
    assert_eq!(rows[0]["Due"], "2026-12-03", "{t}");
    let r = s.tool("query", serde_json::json!({"view": "nosuch"}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(
        text(&r).contains("Open") && text(&r).contains("Done"),
        "{r}"
    );
    let r = s.tool("describe", serde_json::json!({"table": "nosuch"}));
    assert_eq!(r["result"]["isError"], true, "{r}");
}

#[test]
fn test_mcp_on_a_base_file() {
    // [ai.mcp-views-shown] `.base` のファイルで起動 → describe のまとめにビュー、絞り込みの無いビューは every row。
    // 先頭のビューに絞り込みが無ければ、query は JSON の行だけ。
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "mdgrid-mcp-basefile-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(root.join("v/T")).unwrap();
    std::fs::write(root.join("v/T/a.md"), A).unwrap();
    std::fs::write(
        root.join("v/T.base"),
        "filters:\n  and:\n    - file.inFolder(\"T\")\nviews:\n  - type: table\n    name: All\n    order:\n      - status\n  - type: table\n    name: Todo\n    filters: status == \"todo\"\n    order:\n      - status\n",
    )
    .unwrap();
    let mut s = Server::start_in(&root, &root, &["v/T.base", "--mcp"]);
    init(&mut s);
    let t = text(&s.tool("describe", serde_json::json!({})));
    assert!(t.contains("All (every row)"), "{t}");
    assert!(
        t.contains("Todo (only rows where status == \"todo\")"),
        "{t}"
    );
    let t = text(&s.tool("query", serde_json::json!({})));
    assert_eq!(t.lines().count(), 1, "{t}");
    let rows: Vec<serde_json::Value> = serde_json::from_str(&t).unwrap();
    assert_eq!(rows.len(), 1, "{t}");
}

#[test]
fn test_mcp_describe_summary_other_lines() {
    // [ai.mcp-describe-rules] まとめに、名前の頭(name_head が hide でない表)・必須の列・空にできない列・then で一緒に入る値・
    // ai.write が空のときの行。
    let root = ledger(
        "describe-more",
        "[table.new_note]\nname = \"T-\"\nrequired = [\"due\"]\n[table.rules.status]\nrequired = true\n[table.rules.status.then]\ndone = { done_at = \"{date}\" }\n[table.ai]\nwrite = []\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    let t = text(&s.tool("describe", serde_json::json!({})));
    let head: String = t
        .lines()
        .take_while(|l| l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(head.contains("T-"), "{head}");
    assert!(head.contains("create needs a value for: due"), "{head}");
    assert!(head.contains("must not be empty: status"), "{head}");
    assert!(
        head.contains("Setting status to done with update also fills in done_at"),
        "{head}"
    );
    assert!(head.contains("ai.write is empty"), "{head}");
}

#[test]
fn test_mcp_create_keeps_numbers_booleans_and_list_items_as_given() {
    // [stest -> req~ai.mcp-create-typed~1] 型の決まっていない列に数 3・真偽 true・並び ["home", "a,b"] → ノートに数・真偽・
    // 2つの要素のリストで入る。文字 "3" は文字のまま。続く query の filter `count > 2` に当たる。
    let root = ledger("create-typed", "");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "create",
        serde_json::json!({"name": "x", "values": {
            "count": 3, "ratio": 1.5, "ok": true, "tags": ["home", "a,b"], "code": "3", "a=b": "c",
        }}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let rows: Vec<serde_json::Value> = serde_json::from_str(
        text(&s.tool("query", serde_json::json!({"filter": "count > 2"})))
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["count"], 3, "{rows:?}");
    assert_eq!(rows[0]["ratio"], 1.5, "{rows:?}");
    assert_eq!(rows[0]["ok"], true, "{rows:?}");
    assert_eq!(
        rows[0]["tags"],
        serde_json::json!(["home", "a,b"]),
        "{rows:?}"
    );
    assert_eq!(rows[0]["code"], "3", "{rows:?}");
    assert_eq!(rows[0]["a=b"], "c", "{rows:?}");
}

#[test]
fn test_mcp_create_refuses_a_value_of_the_wrong_json_type() {
    // [stest -> req~ai.mcp-create-typed~1] 日付の列に数、数の列に真偽、チェックの列に並び → 誤りで作らない。
    let root = ledger(
        "create-typed-bad",
        "[table.types]\ndue = \"date\"\ncount = \"number\"\nok = \"checkbox\"\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    for values in [
        serde_json::json!({"due": 20_261_220}),
        serde_json::json!({"count": true}),
        serde_json::json!({"ok": ["a"]}),
    ] {
        let r = s.tool(
            "create",
            serde_json::json!({"name": "bad", "values": values}),
        );
        assert_eq!(r["result"]["isError"], true, "{values} → {r}");
    }
    assert!(!root.join("notes/t/bad.md").exists());
}

#[test]
fn test_mcp_update_sets_a_declared_column_no_note_has_yet() {
    // [stest -> req~cli.apply-declared-columns~1] どのノートにも無い、型を書いた列 tags に update → 入る。
    // 表に置いていない名前 nosuch → 誤りで書かない。
    let root = ledger("update-declared", "[table.types]\ntags = \"list\"\n");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "r", "changes": [{"path": "notes/t/a.md", "tags": ["a", "b"]}]}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let note = std::fs::read_to_string(root.join("notes/t/a.md")).unwrap();
    assert!(
        note.contains("tags:") && note.contains("- a") && note.contains("- b"),
        "{note}"
    );
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "r", "changes": [{"path": "notes/t/a.md", "nosuch": "x"}]}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        note
    );
}

#[test]
fn test_mcp_update_takes_the_shown_name_of_a_column_outside_the_view() {
    // [stest -> req~cli.apply-declared-columns~1] ビューに無く、どのノートにも無い列 done_at を、見出しの名前 Done で update → done_at が入る。
    let root = base_ledger("update-shown");
    let mut s = Server::start_in(&root, &root, &["notes", "--mcp"]);
    init(&mut s);
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "r", "changes": [{"path": "notes/Tasks/a.md", "Done": "2026-12-10"}]}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let note = std::fs::read_to_string(root.join("notes/Tasks/a.md")).unwrap();
    assert!(note.contains("done_at: 2026-12-10"), "{note}");
    assert!(!note.contains("Done"), "{note}");
}

#[test]
fn test_mcp_update_refuses_an_unreadable_repeat_rule() {
    // [stest -> req~routine.rule-type-writes~1] 型が `recurrence` の列 `repeat` に update で `月の終わりごろ` を渡す →
    // 誤りで、ノートのバイトは変わらず、答えに列の名前・値・読めない理由と書ける形の例。
    let root = ledger(
        "update-rule",
        "[table.types]\nrepeat = \"recurrence\"\n\n[table.ai]\nwrite = [\"repeat\"]\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("query", serde_json::json!({}));
    let rows: serde_json::Value = serde_json::from_str(&text(&r)).unwrap_or_default();
    let (path, rev) = (rows[0]["path"].clone(), rows[0]["_rev"].clone());
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "繰り返しを足す", "changes": [{"path": path, "_rev": rev, "repeat": "月の終わりごろ"}]}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    let t = text(&r);
    assert!(
        t.contains("repeat")
            && t.contains("月の終わりごろ")
            && t.contains("unreadable rule")
            && t.contains("monthly 2nd tue"),
        "{t}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        A
    );
    // 読める決まりは書ける。
    let r = s.tool("query", serde_json::json!({}));
    let rows: serde_json::Value = serde_json::from_str(&text(&r)).unwrap_or_default();
    let (path, rev) = (rows[0]["path"].clone(), rows[0]["_rev"].clone());
    let r = s.tool(
        "update",
        serde_json::json!({"reason": "繰り返しを足す", "changes": [{"path": path, "_rev": rev, "repeat": "monthly 2nd tue"}]}),
    );
    assert_ne!(r["result"]["isError"], true, "{r}");
    assert!(
        std::fs::read_to_string(root.join("notes/t/a.md"))
            .unwrap()
            .contains("repeat: monthly 2nd tue"),
        "{r}"
    );
    // 書いた決まりの次の3回の日を答えに添える(今日は 2026-12-18)。
    let t = text(&r);
    for d in ["2027-01-12", "2027-02-09", "2027-03-09"] {
        assert!(t.contains(d), "{d}: {t}");
    }
}

#[test]
fn test_mcp_describe_lists_repeat_rule_forms() {
    // [utest -> req~routine.rule-type-describe~1] 型が `recurrence` の列のある表の describe → その列に、`every 3m`・`3ヶ月ごと`・
    // `monthly 2nd tue`・`毎月 第2火曜` を含む書き方の一覧と、扱わない繰り返し(振替・営業日・完了日から数える)が付く。
    let root = ledger("describe-rule", "[table.types]\nrepeat = \"recurrence\"\n");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("describe", serde_json::json!({}));
    let t = text(&r);
    let line = t
        .lines()
        .find(|l| l.contains("repeat hold"))
        .unwrap_or_else(|| panic!("{t}"));
    for want in [
        "every 3m",
        "3ヶ月ごと",
        "monthly 2nd tue",
        "毎月 第2火曜",
        "business day",
        "weekend or holiday",
        "finished",
    ] {
        assert!(line.contains(want), "{want}: {line}");
    }
}

/// 本文 `body` のノート `notes/t/a.md` の台帳(印に表 `t` と `table_extra`)。
fn body_ledger(name: &str, table_extra: &str, body: &str) -> PathBuf {
    let root = ledger(name, table_extra);
    std::fs::write(
        root.join("notes/t/a.md"),
        format!("---\nstatus: todo\n---\n{body}"),
    )
    .unwrap();
    root
}

/// `query` の最初の行の path と _rev。
fn first_row(s: &mut Server) -> (serde_json::Value, serde_json::Value) {
    let r = s.tool("query", serde_json::json!({}));
    let rows: serde_json::Value = serde_json::from_str(&text(&r)).unwrap_or_default();
    (rows[0]["path"].clone(), rows[0]["_rev"].clone())
}

#[test]
fn test_mcp_edit_body_appends_under_a_heading() {
    // [stest -> req~ai.mcp-edit-body~1] edit_body で「## やること」の下に「- 卵」→ isError が偽で答えにパス。本文は
    // `## やること\n- 牛乳\n- 卵\n` で、フロントマターは変わらない。
    let root = body_ledger("body-append", "", "## やること\n- 牛乳\n");
    let mut s = Server::start(&root);
    init(&mut s);
    let (path, rev) = first_row(&mut s);
    let r = s.tool(
        "edit_body",
        serde_json::json!({"reason": "足す", "edits": [{"path": path, "_rev": rev, "append": "- 卵", "under": "## やること"}]}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(text(&r).contains("a.md"), "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        "---\nstatus: todo\n---\n## やること\n- 牛乳\n- 卵\n"
    );
}

#[test]
fn test_mcp_edit_body_refuses_stale_rows_and_limited_ai_write() {
    // [stest -> req~ai.mcp-edit-body~1] query のあとに外でフロントマターを直した → isError が真で変わらない。
    // `[table.ai] write = ["status"]` → isError が真で、理由に `_body`。ノートは変わらない。
    let root = body_ledger("body-stale", "", "## やること\n");
    let mut s = Server::start(&root);
    init(&mut s);
    let (path, rev) = first_row(&mut s);
    let outside = "---\nstatus: doing\n---\n## やること\n";
    std::fs::write(root.join("notes/t/a.md"), outside).unwrap();
    let r = s.tool(
        "edit_body",
        serde_json::json!({"reason": "x", "edits": [{"path": path, "_rev": rev, "append": "y"}]}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        outside
    );
    let root = body_ledger(
        "body-limited",
        "[table.ai]\nwrite = [\"status\"]\n",
        "## やること\n",
    );
    let mut s = Server::start(&root);
    init(&mut s);
    let (path, rev) = first_row(&mut s);
    let r = s.tool(
        "edit_body",
        serde_json::json!({"reason": "x", "edits": [{"path": path, "_rev": rev, "append": "y"}]}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(text(&r).contains("_body"), "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        "---\nstatus: todo\n---\n## やること\n"
    );
}

/// 本文の雛形 `tpl.md`(`## やること\n## メモ\n`)の表の台帳。
fn template_ledger(name: &str, body: &str) -> PathBuf {
    let root = body_ledger(name, "[table.new_note]\nbody = \"tpl.md\"\n", body);
    std::fs::write(root.join("notes/tpl.md"), "## やること\n## メモ\n").unwrap();
    root
}

#[test]
fn test_mcp_edit_body_reports_a_broken_template() {
    // [stest -> req~ai.mcp-edit-body~1] 雛形の表で「## メモ」の見出しの行を消す → isError が偽でノートは直り、答えの文に
    // 「## メモ」が無いことを知らせる行。
    let root = template_ledger("body-tpl", "## やること\n## メモ\nm\n");
    let mut s = Server::start(&root);
    init(&mut s);
    let (path, rev) = first_row(&mut s);
    let r = s.tool(
        "edit_body",
        serde_json::json!({"reason": "x", "edits": [{"path": path, "_rev": rev, "replace": "## メモ\n", "with": ""}]}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(
        std::fs::read_to_string(root.join("notes/t/a.md")).unwrap(),
        "---\nstatus: todo\n---\n## やること\nm\n"
    );
    assert!(
        text(&r)
            .lines()
            .any(|l| l.contains("_body") && l.contains("## メモ")),
        "{r}"
    );
}

#[test]
fn test_mcp_check_template_only_when_asked() {
    // [stest -> req~ai.mcp-check-template~1] 本文 `## やること\n` のノート → check を template つきで呼ぶと「## メモ」の行がある。
    // template なしでは無い。
    let root = template_ledger("check-tpl", "## やること\n");
    let mut s = Server::start(&root);
    init(&mut s);
    let r = s.tool("check", serde_json::json!({"template": true}));
    assert!(
        text(&r)
            .lines()
            .any(|l| l.contains("a.md") && l.contains("## メモ")),
        "{r}"
    );
    let r = s.tool("check", serde_json::json!({}));
    assert!(!text(&r).contains("## メモ"), "{r}");
}
