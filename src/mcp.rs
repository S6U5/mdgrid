//! MCP の口(ai.mcp-server・ai.mcp-tools・ai.mcp-update): `mdgrid <台帳> --mcp` は、標準入力と標準出力で MCP
//! (JSON-RPC 2.0、1行に1つのメッセージ)を話す。手元だけで動き、ネットにはつながない。
//!
//! 道具は表の一覧・表の設定・行を読む・数える・点検・直す・作る・本文を直すの8つ。読み書きは、mdgrid 自身の `--print`・
//! `--count`・`--check`・`--apply … --propose`・`--new-note … --set`・`--edit-body … --propose` を、決まった引数で(シェルを
//! 通さずに)走らせて同じ道を通す(検査と書き戻しを二重に持たない)。起動で渡した台帳のパスをいつも先頭に渡すので、その台帳の外は読み書きしない。
//!
//! パスを渡さずに起動して、登録した表(places.toml)があるときは、登録した表を名前で選ぶ口になる(ai.mcp-places)。
//! `tables` は登録を並べ、ほかの道具は `table` の登録の名前から、その登録のパス(とビュー)を台帳として同じ道を通す。

use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use mdgrid::places::Place;

/// 答えられる MCP の版(新しい順)。相手の版が無ければ先頭の版で答える。
const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// `query` の既定の行の数の上限と、上げられる上限。
const QUERY_LIMIT: usize = 200;
const QUERY_MAX: usize = 2000;

/// 道具の定義(`tools/list`)。
fn tools() -> serde_json::Value {
    let table = serde_json::json!({"type": "string", "description": "Table name in the ledger (see the tables tool). Omit for the table mdgrid was started with."});
    let view = serde_json::json!({"type": "string", "description": "View name of the table. Omit for the table's first view. A view can hide rows (for example finished tasks): tables lists the view names and describe their filters."});
    let filter = serde_json::json!({"type": ["string", "array"], "items": {"type": "string"}, "description": "Obsidian Bases filter expression(s), e.g. status == \"todo\" or due <= today() + \"7d\". Several are all required."});
    serde_json::json!([
        {
            "name": "tables",
            "description": "List the tables of this ledger: name, path, views (the view names) and view (the view that query, count and check read when you pass none).",
            "inputSchema": {"type": "object", "properties": {}},
        },
        {
            "name": "describe",
            "description": "Show the settings of a table as TOML: column types ([types]), allowed values and rules ([rules]), what a new note gets ([new_note]: its folder, the head of its name, the values filled in for you under [new_note.set], and the columns that must be given under required), and ai.write (the columns you may change directly: [\"*\"], the default, means every column; changes to other columns become proposals for a person to review). Read it before create or update when you do not know the table.",
            "inputSchema": {"type": "object", "properties": {"table": table, "view": view}},
        },
        {
            "name": "query",
            "description": "Read rows of one view as a JSON array of objects: path, the view's columns, and _rev. Keep path and _rev when you send changes to update. Rows the view filters out are not returned; when the view has a filter of its own, a line after the JSON says so and names the other views.",
            "inputSchema": {"type": "object", "properties": {
                "table": table, "view": view, "filter": filter,
                "sort": {"type": ["string", "array"], "items": {"type": "string"}, "description": "Column to sort by, column:desc for descending. Several break ties."},
                "limit": {"type": "integer", "minimum": 1, "maximum": QUERY_MAX, "description": "Most rows to return (default 200)."},
            }},
        },
        {
            "name": "count",
            "description": "Count the rows of one view (the first view unless you pass view; rows the view filters out are not counted), optionally filtered.",
            "inputSchema": {"type": "object", "properties": {"table": table, "view": view, "filter": filter}},
        },
        {
            "name": "check",
            "description": "Check the rows against the table's rules (types, required columns, allowed values). One problem per line: path:line: column: reason. With template true, also check that each note's body has the headings of the table's body template ([new_note] body) in the template's order (problems in the column _body).",
            "inputSchema": {"type": "object", "properties": {"table": table, "view": view,
                "template": {"type": "boolean", "description": "Also compare each note's body headings with the table's body template."},
            }},
        },
        {
            "name": "update",
            "description": "Change values. Each change is an object with path and _rev from query plus the columns to set. Columns allowed by the ledger's ai.write are written (by default every column); when the ledger limits ai.write, a change to any other column is left as a proposal that a person reviews in mdgrid, and the answer says how many. The table's own follow-up rules run as they do on the screen (for example, setting status to done can fill in the done date), so set only what you mean to change. A value outside a column's allowed values is written and then listed in the answer: fix it with another update. A row whose note changed after your query is refused: query again and redo the change.",
            "inputSchema": {"type": "object", "required": ["reason", "changes"], "properties": {
                "table": table, "view": view,
                "reason": {"type": "string", "description": "One line on why, shown to the person who reviews the proposal."},
                "changes": {"type": "array", "items": {"type": "object", "required": ["path"], "properties": {"path": {"type": "string"}, "_rev": {"type": "string"}}, "additionalProperties": true}},
            }},
        },
        {
            "name": "create",
            "description": "Create one new note (a new row, such as a task) the way the mdgrid screen does: the table's [new_note] settings decide the folder, the head of the name, the values filled in for you and the body template, so pass only the name and the values you want to set. Returns the path of the new note; an existing note is never overwritten. Values are read by the column type (dates as YYYY-MM-DD) and a value of the wrong type creates nothing. If a value is not one of the allowed values, the note is created and the problem is listed in the answer: fix it with update. Name the columns by their keys (describe lists them; the names query shows are also accepted). A column the table does not have is written as a new key and named in the answer. Call describe first to see the column types, the allowed values and the required columns.",
            "inputSchema": {"type": "object", "required": ["name"], "properties": {
                "table": table,
                "name": {"type": "string", "description": "Name of the note without .md, e.g. the task's title. The table may put a head such as today's date before it."},
                "values": {"type": "object", "additionalProperties": true, "description": "Columns to set, e.g. {\"due\": \"2026-12-20\", \"priority\": \"p1\", \"tags\": [\"home\", \"shop\"]}. A list column takes an array."},
            }},
        },
        {
            "name": "edit_body",
            "description": "Change the body of notes (the Markdown text after the front matter), such as a log or notes section. Each edit has path and _rev from query, and either replace and with (replace that exact text, which must appear exactly once in the body; with may be empty to delete it) or append and under (add lines at the end of the body, or at the end of the section under that heading, e.g. \"## Log\"). The whole body is never overwritten, and the front matter is never touched: change column values with update. If one edit cannot be applied, nothing is written. A note whose front matter changed after your query is refused: query again. The ledger's ai.write must allow \"_body\" (the default [\"*\"] does); otherwise nothing is written. If a changed note no longer follows the table's body template, the answer lists the headings that are missing or out of order.",
            "inputSchema": {"type": "object", "required": ["reason", "edits"], "properties": {
                "table": table,
                "reason": {"type": "string", "description": "One line on why."},
                "edits": {"type": "array", "items": {"type": "object", "required": ["path"], "properties": {
                    "path": {"type": "string"}, "_rev": {"type": "string"},
                    "replace": {"type": "string", "description": "Exact text in the body to replace (one place only)."},
                    "with": {"type": "string", "description": "New text for replace."},
                    "append": {"type": "string", "description": "Lines to add."},
                    "under": {"type": "string", "description": "Heading line of the section to add to, e.g. \"## Log\". Omit to add at the end of the body."},
                }}},
            }},
        },
    ])
}

/// 標準入力の要求に答え続け、閉じたら終わる。
/// `no_paths` は、起動でパスを渡さなかったこと(そのとき `paths` は今のフォルダ)。
pub(crate) fn serve(
    paths: &[PathBuf],
    table: Option<&str>,
    view: Option<&str>,
    no_paths: bool,
) -> ExitCode {
    // ai.mcp-places: パスを渡さない起動は、登録した表があればそれを名前で選ぶ口にする(無ければ今までどおり今のフォルダ)。
    let places = if no_paths {
        mdgrid::config::config_path()
            .as_deref()
            .and_then(Path::parent)
            .map(|dir| mdgrid::places::load(dir).0)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            // UTF-8 でない行は、JSON として読めない行と同じに答えて続ける(口を黙って終わらせない)。
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                let reply = error(
                    serde_json::Value::Null,
                    -32700,
                    "parse error: the line is not UTF-8",
                );
                if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
                    break;
                }
                continue;
            }
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer(&line, paths, table, view, &places) {
            if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
                break;
            }
        }
    }
    ExitCode::SUCCESS
}

/// 1つのメッセージに答える(通知には答えない)。
fn answer(
    line: &str,
    paths: &[PathBuf],
    table: Option<&str>,
    view: Option<&str>,
    places: &[Place],
) -> Option<serde_json::Value> {
    let msg: serde_json::Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(error(
                serde_json::Value::Null,
                -32700,
                &format!("parse error: {e}"),
            ))
        }
    };
    let id = msg.get("id").cloned();
    let method = msg
        .get("method")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let params = msg
        .get("params")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let id = id?; // 通知(id の無いもの)には答えない
    let result = match method {
        "initialize" => {
            let asked = params
                .get("protocolVersion")
                .and_then(serde_json::Value::as_str);
            let version = asked
                .filter(|v| VERSIONS.contains(v))
                .unwrap_or(VERSIONS[0]);
            serde_json::json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "mdgrid", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "mdgrid shows folders of Markdown notes as tables (one row per note, one column per front matter key). Prefer these tools to reading or editing the .md files yourself: query filters and sorts every note of a table in one call, create makes a note with the table's own folder, name, preset values and body template, and update checks values against the table's types and refuses rows that changed after you read them. Start with tables, then describe (its first lines summarize what create and update need: preset values, required columns, column types, allowed values). update writes directly unless the ledger limits ai.write to some columns; then the other changes become proposals for a person to review. To change the text of a note below its front matter, use edit_body (replace one exact text, or append lines at the end or under a heading); never overwrite the whole body.",
            })
        }
        "ping" => serde_json::json!({}),
        "tools/list" => serde_json::json!({"tools": tools()}),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}));
            let called = if places.is_empty() {
                call(name, &args, paths, table, view)
            } else {
                call_place(name, &args, places)
            };
            match called {
                Some((text, is_error)) => serde_json::json!({
                    "content": [{"type": "text", "text": text}],
                    "isError": is_error,
                }),
                None => return Some(error(id, -32602, &format!("unknown tool: {name}"))),
            }
        }
        _ => return Some(error(id, -32601, &format!("method not found: {method}"))),
    };
    Some(serde_json::json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn error(id: serde_json::Value, code: i64, message: &str) -> serde_json::Value {
    serde_json::json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// 文字か文字の並びの引数を、並びにする。
fn strings(v: Option<&serde_json::Value>) -> Vec<String> {
    match v {
        Some(serde_json::Value::String(s)) => vec![s.clone()],
        Some(serde_json::Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

/// 登録した表の、AI に見せる名前。同じ名前が2つあれば「分類/名前」(tbd~connector-places-duplicate)。
fn place_label(place: &Place, places: &[Place]) -> String {
    let same = places.iter().filter(|p| p.name == place.name).count();
    if same > 1 && !place.group.is_empty() {
        format!("{}/{}", place.group, place.name)
    } else {
        place.name.clone()
    }
}

/// 登録した表を名前で選ぶ口(ai.mcp-places)の道具: `tables` は登録を並べ、ほかは `table` の登録の表で走らせる。
fn call_place(name: &str, args: &serde_json::Value, places: &[Place]) -> Option<(String, bool)> {
    let labels = || {
        places
            .iter()
            .map(|p| place_label(p, places))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if name == "tables" {
        // tbd~connector-places-scope: 登録した表の全部を見せる。
        let rows: Vec<serde_json::Value> = places
            .iter()
            .map(|p| {
                serde_json::json!({
                    "name": place_label(p, places),
                    "group": p.group,
                    "path": p.path.to_string_lossy(),
                    "view": p.view,
                })
            })
            .collect();
        return Some((serde_json::Value::Array(rows).to_string(), false));
    }
    if !tools()
        .as_array()
        .is_some_and(|t| t.iter().any(|x| x["name"] == name))
    {
        return None;
    }
    let Some(asked) = args.get("table").and_then(serde_json::Value::as_str) else {
        return Some((
            format!(
                "table is required: pass the name of a registered table ({})",
                labels()
            ),
            true,
        ));
    };
    // 名前そのままか「分類/名前」で選ぶ。名前だけで2つに当たれば、選ばずに候補を返す。
    let hits: Vec<&Place> = places
        .iter()
        .filter(|p| p.name == asked || format!("{}/{}", p.group, p.name) == asked)
        .collect();
    let place = match hits.as_slice() {
        [one] => *one,
        [] => {
            return Some((
                format!(
                    "no registered table named {asked}. Registered tables: {}",
                    labels()
                ),
                true,
            ))
        }
        _ => {
            return Some((
                format!(
                    "{asked} matches several registered tables. Pick one of: {}",
                    labels()
                ),
                true,
            ))
        }
    };
    // 登録のパスを台帳として、表の名前は渡さずに同じ道を通す(ビューは、渡されなければ登録のビュー)。
    let mut rest = args.clone();
    if let Some(map) = rest.as_object_mut() {
        map.remove("table");
    }
    call(
        name,
        &rest,
        std::slice::from_ref(&place.path),
        None,
        place.view.as_deref(),
    )
}

/// 道具を走らせる: (答えの文, 誤りか)。知らない道具は None。
fn call(
    name: &str,
    args: &serde_json::Value,
    paths: &[PathBuf],
    table: Option<&str>,
    view: Option<&str>,
) -> Option<(String, bool)> {
    let get = |k: &str| args.get(k).and_then(serde_json::Value::as_str);
    let mut base: Vec<OsString> = paths.iter().map(|p| p.clone().into_os_string()).collect();
    if let Some(t) = get("table").or(table) {
        base.push("--table".into());
        base.push(t.into());
    }
    if let Some(v) = get("view").or(view) {
        base.push("--view".into());
        base.push(v.into());
    }
    let with = |extra: &[&str], more: Vec<OsString>| -> Vec<OsString> {
        let mut a = base.clone();
        a.extend(extra.iter().map(OsString::from));
        a.extend(more);
        a
    };
    let filters: Vec<OsString> = strings(args.get("filter"))
        .into_iter()
        .flat_map(|f| [OsString::from("--filter"), OsString::from(f)])
        .collect();
    Some(match name {
        "tables" => (tables_json(paths), false),
        "describe" => {
            let (text, err) = run(
                &with(&["--print-config", "--resolved"], Vec::new()),
                None,
                false,
            );
            if err {
                (text, true)
            } else {
                // ai.mcp-describe-rules: 作る・直すときに要る決まりを、長い設定の頭にまとめて添える。
                let base = base_of(paths, get("table").or(table));
                let extra = base.as_ref().map(table_lines).unwrap_or_default();
                (format!("{}{text}", summary(&text, &extra)), false)
            }
        }
        "count" => run(&with(&["--count"], filters), None, false),
        "check" => {
            let template = args.get("template").and_then(serde_json::Value::as_bool) == Some(true);
            let extra: &[&str] = if template {
                &["--check", "--template"]
            } else {
                &["--check"]
            };
            run(&with(extra, Vec::new()), None, true)
        }
        "query" => {
            let sorts: Vec<OsString> = strings(args.get("sort"))
                .into_iter()
                .flat_map(|s| [OsString::from("--sort"), OsString::from(s)])
                .collect();
            let mut more = filters;
            more.extend(sorts);
            let (text, err) = run(
                &with(&["--print", "--with-path", "--format", "json"], more),
                None,
                false,
            );
            if err {
                return Some((text, true));
            }
            let limit = args
                .get("limit")
                .and_then(serde_json::Value::as_u64)
                .map_or(QUERY_LIMIT, |n| (n as usize).clamp(1, QUERY_MAX));
            // ai.mcp-views-shown: ビューを選ばずに読んだ行が、既定のビューの絞り込みを通った行だけなら、そう添える。
            let note = if get("view").or(view).is_none() {
                base_of(paths, get("table").or(table))
                    .as_ref()
                    .and_then(view_note)
                    .map(|n| format!("\n{n}"))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            match serde_json::from_str::<Vec<serde_json::Value>>(&text) {
                Ok(rows) if rows.len() > limit => {
                    let shown = serde_json::Value::Array(rows[..limit].to_vec());
                    (format!("{shown}\n(showing {limit} of {} rows; narrow it with filter or raise limit){note}", rows.len()), false)
                }
                Ok(rows) => (format!("{}{note}", serde_json::Value::Array(rows)), false),
                Err(_) => (text, false),
            }
        }
        "update" => {
            let Some(reason) = get("reason").filter(|r| !r.trim().is_empty()) else {
                return Some(("update needs a non-empty reason".into(), true));
            };
            let Some(changes) = args.get("changes").filter(|c| c.is_array()) else {
                return Some(("update needs changes: an array of objects with path, _rev and the columns to set".into(), true));
            };
            let (done, err) = run(
                &with(&["--apply", "-", "--propose"], vec![reason.into()]),
                Some(&changes.to_string()),
                false,
            );
            if err {
                return Some((done, true));
            }
            // ai.mcp-update-warns: 書いたノートの、型と決まりに合わない値を答えに添える(`create` と同じに、書いてから知らせる)。
            let (problems, _) = run(&with(&["--check"], Vec::new()), None, true);
            let mine = problems_of(&problems, &done);
            if mine.is_empty() {
                (done, false)
            } else {
                (format!("{done}\nWritten, but these values in the notes you changed do not fit the table's rules (see describe; fix them with update):\n{}", mine.join("\n")), false)
            }
        }
        "edit_body" => {
            let Some(reason) = get("reason").filter(|r| !r.trim().is_empty()) else {
                return Some(("edit_body needs a non-empty reason".into(), true));
            };
            let Some(edits) = args.get("edits").filter(|c| c.is_array()) else {
                return Some(("edit_body needs edits: an array of objects with path, _rev and either replace and with, or append (and under)".into(), true));
            };
            // ai.mcp-edit-body: `--edit-body - --propose` と同じ道。ビューは本文の直しに関わらないので渡さない。
            let mut a: Vec<OsString> = paths.iter().map(|p| p.clone().into_os_string()).collect();
            if let Some(t) = get("table").or(table) {
                a.push("--table".into());
                a.push(t.into());
            }
            let table_args = a.clone();
            a.extend(["--edit-body", "-", "--propose"].map(OsString::from));
            a.push(reason.into());
            let (done, err) = run(&a, Some(&edits.to_string()), false);
            if err {
                return Some((done, true));
            }
            // 直したノートが本文の雛形の見出しに沿っていなければ、その問題の行を添える(雛形の無い表は添えない)。
            let mut check = table_args;
            check.extend(["--check", "--template"].map(OsString::from));
            let (problems, bad) = run(&check, None, true);
            let mine: Vec<&str> = if bad {
                Vec::new()
            } else {
                problems_of(&problems, &done)
                    .into_iter()
                    .filter(|l| l.contains(": _body: "))
                    .collect()
            };
            if mine.is_empty() {
                (done, false)
            } else {
                (format!("{done}\nWritten, but the body no longer follows the table's body template (fix it with edit_body):\n{}", mine.join("\n")), false)
            }
        }
        "create" => {
            let Some(note) = get("name").filter(|n| !n.trim().is_empty()) else {
                return Some(("create needs a non-empty name".into(), true));
            };
            // ai.mcp-create-columns: 見出しの名前(`query` が返す名前)で渡した列は、ノートのキーに直す。
            let base = base_of(paths, get("table").or(table));
            let (values, unknown) = keyed(args.get("values"), base.as_ref());
            let sets = match set_args(values.as_ref()) {
                Ok(s) => s,
                Err(why) => return Some((why, true)),
            };
            // ai.mcp-create: `--new-note` と同じ道。ビューは新しいノートに関わらないので渡さない。
            let mut a: Vec<OsString> = paths.iter().map(|p| p.clone().into_os_string()).collect();
            if let Some(t) = get("table").or(table) {
                a.push("--table".into());
                a.push(t.into());
            }
            let table_args = a.clone();
            // ai.mcp-create-in-table: フォルダの表は、そのフォルダを渡して作る(cli.new-note-table-folder の道)。印の根と
            // 表の名前で作ると、`[new_note] folder` の無い表では印の根にできて、表の行にならない。
            // 渡したフォルダが印の根かその表のフォルダのとき、渡した書き方のままで表のフォルダを指す(答えのパスの形を変えない)。
            let folder = paths.first().filter(|p| p.is_dir()).and_then(|start| {
                let root = mdgrid::workspace::find_marker(start)?;
                let full = table_path(paths, get("table").or(table)).filter(|p| p.is_dir())?;
                if mdgrid::workspace::same_path(&full, start) {
                    return Some(start.clone());
                }
                let rel = full.strip_prefix(&root).ok()?.to_path_buf();
                mdgrid::workspace::same_path(&root, start).then(|| start.join(rel))
            });
            if let Some(folder) = folder {
                a = vec![folder.into_os_string()];
            }
            a.push("--new-note".into());
            a.push(note.into());
            a.extend(sets);
            let (made, err) = run(&a, None, false);
            if err {
                return Some((made, true));
            }
            // 作ったノートの、型と決まりに合わない値を答えに添える(tbd~ai.mcp-create-rules: 作ってから知らせる)。
            let mut check = table_args;
            check.push("--check".into());
            let (problems, _) = run(&check, None, true);
            let mine = problems_of(&problems, made.lines().next().unwrap_or_default());
            let mut out = made;
            if !mine.is_empty() {
                out.push_str("\nCreated, but these values do not fit the table's rules (see describe; fix them with update):\n");
                out.push_str(&mine.join("\n"));
            }
            if let (false, Some(b)) = (unknown.is_empty(), base.as_ref()) {
                out.push_str(&format!(
                    "\nNote: the table has no column named {}, so it was written to the note as a new key. The table's columns: {}.",
                    unknown.join(", "),
                    b.declared_columns().join(", ")
                ));
            }
            (out, false)
        }
        _ => return None,
    })
}

/// `describe` の答えの頭に添えるまとめ(ai.mcp-describe-rules): 設定の TOML から、新しいノートの決まり(置き場・
/// 名前の頭・前もって入る値・必須の列)と、列の型・候補の値・直に書ける列を、TOML のコメントの行で書く(答えは
/// TOML のまま読める)。読めない設定と、書くことが無いときは空。
fn summary(settings: &str, extra: &[String]) -> String {
    let Ok(conf) = toml::from_str::<toml::Value>(settings) else {
        return String::new();
    };
    let table = |v: Option<&toml::Value>| v.and_then(toml::Value::as_table).cloned();
    let list = |v: Option<&toml::Value>| -> Vec<String> {
        v.and_then(toml::Value::as_array)
            .map(|a| a.iter().map(plain).collect())
            .unwrap_or_default()
    };
    let mut lines: Vec<String> = extra.to_vec();
    if let Some(new_note) = table(conf.get("new_note")) {
        let text = |k: &str| {
            new_note
                .get(k)
                .and_then(toml::Value::as_str)
                .filter(|s| !s.is_empty())
        };
        if let Some(folder) = text("folder") {
            lines.push(format!("create puts new notes in the folder {folder}."));
        }
        match (text("name"), text("name_head")) {
            (Some(head), Some("hide")) => lines.push(format!(
                "create puts the head {head} before the name for you: pass the name without it."
            )),
            (Some(head), _) => lines.push(format!(
                "Names in this table start with {head} (a part in braces is a template, such as {{date:YYYYMMDD}} for today's date): create does not add it, so write that head, filled in, on the name you pass."
            )),
            _ => {}
        }
        if let Some(set) = table(new_note.get("set")).filter(|s| !s.is_empty()) {
            let filled: Vec<String> = set
                .iter()
                .map(|(k, v)| format!("{k} = {}", plain(v)))
                .collect();
            lines.push(format!(
                "create fills these in for you (pass a value only to override): {}.",
                filled.join(", ")
            ));
        }
        let required = list(new_note.get("required"));
        if !required.is_empty() {
            lines.push(format!(
                "create needs a value for: {}.",
                required.join(", ")
            ));
        }
        let ask = list(new_note.get("ask"));
        if !ask.is_empty() {
            lines.push(format!(
                "The screen asks a person for these when a note is made, so set the ones you know: {}.",
                ask.join(", ")
            ));
        }
    }
    if let Some(types) = table(conf.get("types")).filter(|t| !t.is_empty()) {
        let typed: Vec<String> = types
            .iter()
            .map(|(k, v)| format!("{k} ({})", plain(v)))
            .collect();
        lines.push(format!(
            "Column types (dates are YYYY-MM-DD, a list takes an array): {}.",
            typed.join(", ")
        ));
        // routine.rule-type-describe: 繰り返しの決まりの列には、書き方の一覧を添える。
        let rules: Vec<&str> = types
            .iter()
            .filter(|(_, v)| v.as_str() == Some("recurrence"))
            .map(|(k, _)| k.as_str())
            .collect();
        if !rules.is_empty() {
            lines.push(format!(
                "{} hold(s) a repeat rule; create and update refuse a rule that can't be read. {}",
                rules.join(", "),
                mdgrid::recurrence::GUIDE
            ));
        }
    }
    if let Some(rules) = table(conf.get("rules")) {
        let choices: Vec<String> = rules
            .iter()
            .filter_map(|(k, r)| {
                let values = list(r.get("values"));
                (!values.is_empty()).then(|| format!("{k} ({})", values.join(" | ")))
            })
            .collect();
        if !choices.is_empty() {
            lines.push(format!(
                "Columns that take only these values: {}.",
                choices.join(", ")
            ));
        }
        // ai.then-on-write: 値を直すと一緒に入る値。
        for (col, rule) in &rules {
            let Some(then) = rule.get("then").and_then(toml::Value::as_table) else {
                continue;
            };
            for (value, sets) in then {
                let targets: Vec<&str> = sets
                    .as_table()
                    .map(|t| t.keys().map(String::as_str).collect())
                    .unwrap_or_default();
                if !targets.is_empty() {
                    lines.push(format!(
                        "Setting {col} to {value} with update also fills in {} for you.",
                        targets.join(", ")
                    ));
                }
            }
        }
        let needed: Vec<&str> = rules
            .iter()
            .filter(|(_, r)| r.get("required").and_then(toml::Value::as_bool) == Some(true))
            .map(|(k, _)| k.as_str())
            .collect();
        if !needed.is_empty() {
            lines.push(format!(
                "Columns that must not be empty: {}.",
                needed.join(", ")
            ));
        }
    }
    let write = list(conf.get("ai").and_then(|a| a.get("write")));
    lines.push(if write.iter().any(|w| w == "*") {
        "update writes every column directly (ai.write allows all columns).".to_string()
    } else if write.is_empty() {
        "update writes no column directly here (ai.write is empty): every change becomes a proposal for a person to review.".to_string()
    } else {
        format!(
            "update writes these columns directly (ai.write): {}. Changes to other columns become proposals for a person to review.",
            write.join(", ")
        )
    });
    // ai.body-write: 本文を直せるか(`"*"` か `"_body"`)。
    lines.push(if write.iter().any(|w| w == "*" || w == "_body") {
        "edit_body may change note bodies here (ai.write allows _body).".to_string()
    } else {
        "edit_body may not change note bodies here (ai.write has no _body): ask a person to edit the body.".to_string()
    });
    let mut out = String::from("# Summary for create and update (the full settings follow).\n");
    for l in lines {
        out.push_str("# - ");
        out.push_str(&l);
        out.push('\n');
    }
    out.push('\n');
    out
}

/// TOML の値を、まとめの文に書く形にする(文字列は引用符なし、ほかは TOML の書き方のまま。改行は空白に)。
fn plain(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.replace('\n', " "),
        other => other.to_string().replace('\n', " "),
    }
}

/// `create` の `values`(列 → 値のオブジェクト)を、`--set-json <JSON>` の引数にする(数・真偽・並びを型のまま渡す)。
/// 無い・null・空なら引数なし。オブジェクトでない `values` と、入れ子の値は理由を返す。
fn set_args(values: Option<&serde_json::Value>) -> Result<Vec<OsString>, String> {
    let map = match values {
        None | Some(serde_json::Value::Null) => return Ok(Vec::new()),
        Some(serde_json::Value::Object(m)) => m,
        Some(_) => return Err("values must be an object of column names and values".into()),
    };
    for (k, v) in map {
        let nested = match v {
            serde_json::Value::Object(_) => true,
            serde_json::Value::Array(a) => a.iter().any(|x| x.is_array() || x.is_object()),
            _ => false,
        };
        if nested {
            return Err(format!(
                "the value of {k} must be text, a number, true or false, or an array of those"
            ));
        }
    }
    if map.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![
        "--set-json".into(),
        serde_json::Value::Object(map.clone()).to_string().into(),
    ])
}

/// mdgrid 自身を `args` で走らせる(シェルを通さない)。`input` は標準入力に渡す。終了コード 0(`ok1` なら 1 も)のほかは誤り。
fn run(args: &[OsString], input: Option<&str>, ok1: bool) -> (String, bool) {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return (format!("cannot find mdgrid: {e}"), true),
    };
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (format!("cannot run mdgrid: {e}"), true),
    };
    if let (Some(text), Some(mut w)) = (input, child.stdin.take()) {
        let _ = w.write_all(text.as_bytes());
    }
    let out = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => return (format!("mdgrid failed: {e}"), true),
    };
    let stdout = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim_end().to_string();
    let code = out.status.code().unwrap_or(-1);
    let text = match (stdout.is_empty(), stderr.is_empty()) {
        (false, true) => stdout,
        (true, false) => stderr,
        (true, true) => String::new(),
        (false, false) => format!("{stdout}\n{stderr}"),
    };
    (text, !(code == 0 || ok1 && code == 1))
}

/// 台帳の表(印の表。無ければ起動で渡したフォルダ1つ)を JSON の並びにする。
fn tables_json(paths: &[PathBuf]) -> String {
    let start = paths
        .first()
        .map_or_else(|| PathBuf::from("."), Clone::clone);
    let dir = if start.is_file() {
        start
            .parent()
            .map_or_else(|| start.clone(), Path::to_path_buf)
    } else {
        start.clone()
    };
    let tables = mdgrid::workspace::find_marker(&dir)
        .map(|root| {
            let (w, _) = mdgrid::workspace::read_marker(&root);
            w.tables
                .into_iter()
                .map(|t| {
                    let rel = t.path.strip_prefix(&root).map_or_else(|_| t.path.clone(), Path::to_path_buf);
                    // ai.mcp-views-shown: 表のビューの名前と、選ばないときのビュー。
                    let views: Vec<String> = read_base(&t.path)
                        .map(|b| b.views.into_iter().map(|v| v.name).collect())
                        .unwrap_or_default();
                    let view = t.view.clone().or_else(|| views.first().cloned());
                    serde_json::json!({"name": t.name, "path": rel.to_string_lossy(), "view": view, "views": views})
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if tables.is_empty() {
        let name = mdgrid::workspace::stem_of(&start);
        return serde_json::json!([{"name": name, "path": start.to_string_lossy(), "view": null}])
            .to_string();
    }
    serde_json::Value::Array(tables).to_string()
}

/// `.base` の表(ファイルか、印に中身を書いた表)を読む。`.base` でない・読めないなら None。
fn read_base(path: &Path) -> Option<mdgrid::base::Base> {
    if path.extension().is_none_or(|x| x != "base") {
        return None;
    }
    let text = match mdgrid::workspace::inline_base(path) {
        Some((text, _)) => text,
        None => mdgrid::textfile::read_text(path).ok()?,
    };
    mdgrid::base::parse(&text).ok()
}

/// 道具が向く印の表のパス(`.base` かフォルダ): `table` の名前の表、無ければ印の `open` の表。印が無ければ None。
fn table_path(paths: &[PathBuf], table: Option<&str>) -> Option<PathBuf> {
    let start = paths.first()?;
    let dir = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start.clone()
    };
    let root = mdgrid::workspace::find_marker(&dir)?;
    match table {
        Some(name) => {
            let (w, _) = mdgrid::workspace::read_marker(&root);
            Some(w.tables.into_iter().find(|t| t.name == name)?.path)
        }
        None => Some(mdgrid::workspace::marker_open(&root).0?.path),
    }
}

/// 道具が向く表の `.base`: 起動で渡した `.base`、印の表なら `table` の名前の表(無ければ印の `open` の表)。
/// 素のフォルダの表は None。
fn base_of(paths: &[PathBuf], table: Option<&str>) -> Option<mdgrid::base::Base> {
    let start = paths.first()?;
    if start.extension().is_some_and(|x| x == "base") {
        return read_base(start);
    }
    read_base(&table_path(paths, table)?)
}

/// ビューの絞り込みを1つの文にする(無ければ None)。
fn view_filter(v: &mdgrid::base::View) -> Option<String> {
    let exprs = v.filter_exprs(&mut Vec::new());
    (!exprs.is_empty()).then(|| exprs.join(" && "))
}

/// `describe` のまとめに足す行(ai.mcp-views-shown・ai.mcp-create-columns): ビューとその絞り込み、列のキーと見出しの名前。
fn table_lines(base: &mdgrid::base::Base) -> Vec<String> {
    let mut lines = Vec::new();
    if !base.views.is_empty() {
        let views: Vec<String> = base
            .views
            .iter()
            .map(|v| match view_filter(v) {
                Some(f) => format!("{} (only rows where {f})", v.name),
                None => format!("{} (every row)", v.name),
            })
            .collect();
        lines.push(format!(
            "Views: {}. query, count and check read one view, the first one unless you pass view, so rows outside it are not in the answer: pick the view that holds the rows you want.",
            views.join("; ")
        ));
    }
    let named: Vec<String> = base
        .declared_columns()
        .into_iter()
        .filter_map(|c| {
            let title = base.column_title(&c);
            (title != c).then(|| format!("{c} (shown as {title})"))
        })
        .collect();
    if !named.is_empty() {
        lines.push(format!(
            "Columns by key: {}. query answers with the shown names; write filter and sort with the keys.",
            named.join(", ")
        ));
    }
    lines
}

/// ビューを選ばずに `query` した答えに添える行: 先頭のビューに絞り込みがあるときだけ、その絞り込みとほかのビュー。
fn view_note(base: &mdgrid::base::Base) -> Option<String> {
    let first = base.views.first()?;
    let filter = view_filter(first)?;
    let others: Vec<&str> = base.views[1..].iter().map(|v| v.name.as_str()).collect();
    Some(if others.is_empty() {
        format!("(view {}: only rows where {filter})", first.name)
    } else {
        format!(
            "(view {}: only rows where {filter}; other views: {})",
            first.name,
            others.join(", ")
        )
    })
}

/// `--check` の答え `problems` から、`paths`(1行に1つのパス。ほかの行は当たらない)のノートの行を取り出す。
fn problems_of<'a>(problems: &'a str, paths: &str) -> Vec<&'a str> {
    let paths: Vec<&str> = paths.lines().filter(|l| !l.is_empty()).collect();
    problems
        .lines()
        .filter(|l| {
            paths
                .iter()
                .any(|p| l.strip_prefix(p).is_some_and(|r| r.starts_with(':')))
        })
        .collect()
}

/// `create` の `values` のキーを、表の列のキーに直す(ai.mcp-create-columns): 見出しの名前で渡した列はそのキーにし、
/// 表が置いた列のどれでもないキーは、名前を2つ目に返す(値はそのまま書く)。表の `.base` が無ければ何もしない。
fn keyed(
    values: Option<&serde_json::Value>,
    base: Option<&mdgrid::base::Base>,
) -> (Option<serde_json::Value>, Vec<String>) {
    let (Some(serde_json::Value::Object(map)), Some(base)) = (values, base) else {
        return (values.cloned(), Vec::new());
    };
    let columns = base.declared_columns();
    let mut out = serde_json::Map::new();
    let mut unknown = Vec::new();
    for (k, v) in map {
        let key = if columns.contains(k) {
            k.clone()
        } else if let Some(c) = columns.iter().find(|c| base.column_title(c) == *k) {
            c.clone()
        } else {
            unknown.push(k.clone());
            k.clone()
        };
        // 同じ列をキーと見出しの両方で渡したら、キーで渡した値を残す。
        if !(out.contains_key(&key) && key != *k) {
            out.insert(key, v.clone());
        }
    }
    (Some(serde_json::Value::Object(out)), unknown)
}
