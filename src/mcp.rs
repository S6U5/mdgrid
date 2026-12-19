//! MCP の口(ai.mcp-server・ai.mcp-tools・ai.mcp-update): `mdgrid <台帳> --mcp` は、標準入力と標準出力で MCP
//! (JSON-RPC 2.0、1行に1つのメッセージ)を話す。手元だけで動き、ネットにはつながない。
//!
//! 道具は表の一覧・表の設定・行を読む・数える・点検・直す・作るの7つ。読み書きは、mdgrid 自身の `--print`・`--count`・
//! `--check`・`--apply … --propose`・`--new-note … --set` を、決まった引数で(シェルを通さずに)走らせて同じ道を通す(検査と書き戻しを
//! 二重に持たない)。起動で渡した台帳のパスをいつも先頭に渡すので、その台帳の外は読み書きしない。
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
    let view = serde_json::json!({"type": "string", "description": "View name of the table. Omit for the table's default view."});
    let filter = serde_json::json!({"type": ["string", "array"], "items": {"type": "string"}, "description": "Obsidian Bases filter expression(s), e.g. status == \"todo\" or due <= today() + \"7d\". Several are all required."});
    serde_json::json!([
        {
            "name": "tables",
            "description": "List the tables of this ledger (name, path and default view).",
            "inputSchema": {"type": "object", "properties": {}},
        },
        {
            "name": "describe",
            "description": "Show the settings of a table as TOML: column types ([types]), allowed values and rules ([rules]), what a new note gets ([new_note]: its folder, the head of its name, the values filled in for you under [new_note.set], and the columns that must be given under required), and ai.write (the columns you may change directly: [\"*\"], the default, means every column; changes to other columns become proposals for a person to review). Read it before create or update when you do not know the table.",
            "inputSchema": {"type": "object", "properties": {"table": table, "view": view}},
        },
        {
            "name": "query",
            "description": "Read rows as a JSON array of objects: path, the view's columns, and _rev. Keep path and _rev when you send changes to update.",
            "inputSchema": {"type": "object", "properties": {
                "table": table, "view": view, "filter": filter,
                "sort": {"type": ["string", "array"], "items": {"type": "string"}, "description": "Column to sort by, column:desc for descending. Several break ties."},
                "limit": {"type": "integer", "minimum": 1, "maximum": QUERY_MAX, "description": "Most rows to return (default 200)."},
            }},
        },
        {
            "name": "count",
            "description": "Count the rows of a table or view, optionally filtered.",
            "inputSchema": {"type": "object", "properties": {"table": table, "view": view, "filter": filter}},
        },
        {
            "name": "check",
            "description": "Check the rows against the table's rules (types, required columns, allowed values). One problem per line: path:line: column: reason.",
            "inputSchema": {"type": "object", "properties": {"table": table, "view": view}},
        },
        {
            "name": "update",
            "description": "Change values. Each change is an object with path and _rev from query plus the columns to set. Columns allowed by the ledger's ai.write are written (by default every column); when the ledger limits ai.write, a change to any other column is left as a proposal that a person reviews in mdgrid, and the answer says how many. The table's own follow-up rules run as they do on the screen (for example, setting status to done can fill in the done date), so set only what you mean to change. A row whose note changed after your query is refused: query again and redo the change.",
            "inputSchema": {"type": "object", "required": ["reason", "changes"], "properties": {
                "table": table, "view": view,
                "reason": {"type": "string", "description": "One line on why, shown to the person who reviews the proposal."},
                "changes": {"type": "array", "items": {"type": "object", "required": ["path"], "properties": {"path": {"type": "string"}, "_rev": {"type": "string"}}, "additionalProperties": true}},
            }},
        },
        {
            "name": "create",
            "description": "Create one new note (a new row, such as a task) the way the mdgrid screen does: the table's [new_note] settings decide the folder, the head of the name, the values filled in for you and the body template, so pass only the name and the values you want to set. Returns the path of the new note; an existing note is never overwritten. Values are read by the column type (dates as YYYY-MM-DD) and a value of the wrong type creates nothing. If a value is not one of the allowed values, the note is created and the problem is listed in the answer: fix it with update. Call describe first to see the column types, the allowed values and the required columns.",
            "inputSchema": {"type": "object", "required": ["name"], "properties": {
                "table": table,
                "name": {"type": "string", "description": "Name of the note without .md, e.g. the task's title. The table may put a head such as today's date before it."},
                "values": {"type": "object", "additionalProperties": true, "description": "Columns to set, e.g. {\"due\": \"2026-12-20\", \"priority\": \"p1\", \"tags\": [\"home\", \"shop\"]}. A list column takes an array."},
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
        let Ok(line) = line else {
            break;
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
                "instructions": "mdgrid shows folders of Markdown notes as tables (one row per note, one column per front matter key). Prefer these tools to reading or editing the .md files yourself: query filters and sorts every note of a table in one call, create makes a note with the table's own folder, name, preset values and body template, and update checks values against the table's types and refuses rows that changed after you read them. Start with tables, then describe (its first lines summarize what create and update need: preset values, required columns, column types, allowed values). update writes directly unless the ledger limits ai.write to some columns; then the other changes become proposals for a person to review.",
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
                (format!("{}{text}", summary(&text)), false)
            }
        }
        "count" => run(&with(&["--count"], filters), None, false),
        "check" => run(&with(&["--check"], Vec::new()), None, true),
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
            match serde_json::from_str::<Vec<serde_json::Value>>(&text) {
                Ok(rows) if rows.len() > limit => {
                    let shown = serde_json::Value::Array(rows[..limit].to_vec());
                    (format!("{shown}\n(showing {limit} of {} rows; narrow it with filter or raise limit)", rows.len()), false)
                }
                Ok(rows) => (serde_json::Value::Array(rows).to_string(), false),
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
            run(
                &with(&["--apply", "-", "--propose"], vec![reason.into()]),
                Some(&changes.to_string()),
                false,
            )
        }
        "create" => {
            let Some(note) = get("name").filter(|n| !n.trim().is_empty()) else {
                return Some(("create needs a non-empty name".into(), true));
            };
            let sets = match set_args(args.get("values")) {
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
            let path = made.lines().next().unwrap_or_default();
            let mine: Vec<&str> = problems
                .lines()
                .filter(|l| {
                    !path.is_empty() && l.strip_prefix(path).is_some_and(|r| r.starts_with(':'))
                })
                .collect();
            if mine.is_empty() {
                (made, false)
            } else {
                (format!("{made}\nCreated, but these values do not fit the table's rules (see describe; fix them with update):\n{}", mine.join("\n")), false)
            }
        }
        _ => return None,
    })
}

/// `describe` の答えの頭に添えるまとめ(ai.mcp-describe-rules): 設定の TOML から、新しいノートの決まり(置き場・
/// 名前の頭・前もって入る値・必須の列)と、列の型・候補の値・直に書ける列を、TOML のコメントの行で書く(答えは
/// TOML のまま読める)。読めない設定と、書くことが無いときは空。
fn summary(settings: &str) -> String {
    let Ok(conf) = toml::from_str::<toml::Value>(settings) else {
        return String::new();
    };
    let table = |v: Option<&toml::Value>| v.and_then(toml::Value::as_table).cloned();
    let list = |v: Option<&toml::Value>| -> Vec<String> {
        v.and_then(toml::Value::as_array)
            .map(|a| a.iter().map(plain).collect())
            .unwrap_or_default()
    };
    let mut lines: Vec<String> = Vec::new();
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
                "Names in this table start with {head}: put that head on the name you pass to create."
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

/// `create` の `values`(列 → 値のオブジェクト)を、`--set 列=値` の引数にする。並びは `,` でつなぎ(リストの列)、
/// null は飛ばす。オブジェクトでない `values` と、入れ子の値は理由を返す。
fn set_args(values: Option<&serde_json::Value>) -> Result<Vec<OsString>, String> {
    let map = match values {
        None | Some(serde_json::Value::Null) => return Ok(Vec::new()),
        Some(serde_json::Value::Object(m)) => m,
        Some(_) => return Err("values must be an object of column names and values".into()),
    };
    let scalar = |v: &serde_json::Value| match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    let mut out = Vec::new();
    for (column, v) in map {
        let text = match v {
            serde_json::Value::Null => continue,
            serde_json::Value::Array(items) => items
                .iter()
                .map(scalar)
                .collect::<Option<Vec<_>>>()
                .map(|x| x.join(",")),
            other => scalar(other),
        };
        let Some(text) = text else {
            return Err(format!(
                "values.{column} must be a string, a number, true/false or an array of them"
            ));
        };
        out.push("--set".into());
        out.push(format!("{column}={text}").into());
    }
    Ok(out)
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
                    serde_json::json!({"name": t.name, "path": rel.to_string_lossy(), "view": t.view})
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
