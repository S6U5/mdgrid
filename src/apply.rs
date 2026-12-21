//! `--apply <ファイル>`(CLI-17): `--print --with-path` の形の CSV・JSON を読み、各行の `path` のノートの、
//! 今と違うセルだけをためる変更にする。書き込みは画面の保存と同じ道(`Changes`。WB-1〜WB-8)。
//! 理由が1つでもあれば、どれも書かない。既定は差分だけを出し、`--yes` のときだけ書く。
//!
//! 「違うか」は、今の値を `--print` と同じ形(CSV の文字・JSON の値)にして比べる。同じなら型の読み直しも
//! 読むだけの確かめもしない(書き出したものをそのまま戻しても、何も書かない)。

use crate::diff::{diff, DiffLine};
use crate::edit::{edit_error_text, parse, save_error_text, Entry};
use mdgrid::changes::{Changes, Follow, FollowCell, Outcome};
use mdgrid::i18n::Msg;
use mdgrid::print::{value_json, value_plain};
use mdgrid::source::{NewValue, RowId, Source, Value};
use mdgrid::types::{self, DateFormat, Kind};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// 読んだ1行(何行目か(CSV はファイルの行、JSON は何番目か)、path、見出しの名前と値)。
pub(crate) struct Record {
    pub line: usize,
    pub path: String,
    pub cells: Vec<(String, Cell)>,
    /// 書き出したときの行の印(cli.print-rev)。無い・空なら確かめない。
    pub rev: Option<String>,
}

/// セルの値。JSON はその型のまま、CSV は文字。
pub(crate) enum Cell {
    Json(serde_json::Value),
    Text(String),
}

/// 読んだもの: 行と、見出しの名前(CSV は見出しの行、JSON は出てきた鍵の順。`path` を除く)。
pub(crate) struct Input {
    pub records: Vec<Record>,
    pub headers: Vec<String>,
}

/// 中身から形を決めて読む: 最初の空白でない文字が `[` なら JSON(オブジェクトの配列)、ほかは CSV(見出しつき)。
pub(crate) fn read_input(text: &str) -> Result<Input, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // `{` で始まるもの(オブジェクト1つ)も JSON として読み、配列でない理由を返す(CSV として読むと、理由が
    // 「path の列が無い」になって、直し方が分からない)。
    if text.trim_start().starts_with(['[', '{']) {
        read_json(text)
    } else {
        read_csv(text)
    }
}

fn read_json(text: &str) -> Result<Input, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| Msg::ApplyBadJson.fill(&[&e]))?;
    let Some(items) = v.as_array() else {
        return Err(Msg::ApplyBadJson.fill(&[&"not an array (wrap the objects in [ ])"]));
    };
    let mut records = Vec::new();
    let mut headers: Vec<String> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            return Err(Msg::ApplyNoPath.fill(&[&(i + 1)]));
        };
        let Some(path) = obj.get("path").and_then(|p| p.as_str()) else {
            return Err(Msg::ApplyNoPath.fill(&[&(i + 1)]));
        };
        let rev = obj
            .get("_rev")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let mut cells = Vec::new();
        for (k, v) in obj
            .iter()
            .filter(|(k, _)| k.as_str() != "path" && k.as_str() != "_rev")
        {
            if !headers.contains(k) {
                headers.push(k.clone());
            }
            cells.push((k.clone(), Cell::Json(v.clone())));
        }
        records.push(Record {
            line: i + 1,
            path: path.to_string(),
            cells,
            rev,
        });
    }
    Ok(Input { records, headers })
}

/// RFC 4180 の CSV(`"` で囲んだ欄、`""` は `"`、欄の中の改行)。行の終わりは LF か CRLF で、
/// 囲んだ欄の中の CRLF も LF にそろえる(表計算の書き出し)。返すのは (ファイルの何行目から始まるか, 欄)。
fn csv_rows(text: &str) -> Result<Vec<(usize, Vec<String>)>, String> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let mut any = false;
    let mut line = 1;
    let mut start = 1;
    while let Some(c) = chars.next() {
        any = true;
        if c == '\n' {
            line += 1;
        }
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                '\r' if chars.peek() == Some(&'\n') => {}
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push((start, std::mem::take(&mut row)));
                start = line;
                any = false;
            }
            _ => field.push(c),
        }
    }
    if quoted {
        return Err(Msg::ApplyBadCsv.text().into());
    }
    if any {
        row.push(field);
        rows.push((start, row));
    }
    Ok(rows)
}

fn read_csv(text: &str) -> Result<Input, String> {
    let mut rows = csv_rows(text)?.into_iter();
    let Some((_, head)) = rows.next() else {
        return Ok(Input {
            records: Vec::new(),
            headers: Vec::new(),
        });
    };
    let Some(at) = head.iter().position(|h| h == "path") else {
        return Err(Msg::ApplyNoPathColumn.text().into());
    };
    // cli.print-rev: 行の印の列(値として書かない)。
    let rev_at = head.iter().position(|h| h == "_rev");
    let mut seen = HashSet::new();
    for h in &head {
        if !seen.insert(h) {
            return Err(Msg::ApplyDuplicateHeader.fill(&[h]));
        }
    }
    let mut records = Vec::new();
    for (line, r) in rows {
        if r.len() == 1 && r[0].is_empty() {
            continue;
        }
        if r.len() != head.len() {
            return Err(Msg::ApplyCsvWidth.fill(&[&line, &r.len(), &head.len()]));
        }
        records.push(Record {
            line,
            path: r[at].clone(),
            cells: head
                .iter()
                .zip(r.iter())
                .enumerate()
                .filter(|(k, _)| *k != at && Some(*k) != rev_at)
                .map(|(_, (h, v))| (h.clone(), Cell::Text(v.clone())))
                .collect(),
            rev: rev_at.map(|k| r[k].clone()).filter(|s| !s.is_empty()),
        });
    }
    let headers = head
        .into_iter()
        .enumerate()
        .filter(|(k, _)| *k != at && Some(*k) != rev_at)
        .map(|(_, h)| h)
        .collect();
    Ok(Input { records, headers })
}

/// 見出しの名前 → 列の id。開いたビューの列の表示名を先に、次に列の id、`note.` を外した名前、ノートのキー。
/// 表示名と別の列の id が同じ名前・ビューの列にもノートのキーにも無い名前は理由(書くと別の列を変えるか、
/// 打ち間違いのキーを足すため)。`file.*`・`formula.*` は None(読まない)。
pub(crate) fn header_ids(
    headers: &[String],
    view: &[(String, String)],
    keys: &[String],
) -> Result<HashMap<String, Option<String>>, Vec<String>> {
    let mut out = HashMap::new();
    let mut problems = Vec::new();
    for h in headers {
        let by_title: Vec<&String> = view
            .iter()
            .filter(|(_, t)| t == h)
            .map(|(id, _)| id)
            .collect();
        let bare = h.strip_prefix("note.").unwrap_or(h);
        let by_id: Vec<&String> = view
            .iter()
            .filter(|(id, _)| id == bare)
            .map(|(id, _)| id)
            .collect();
        let id = match (by_title.as_slice(), by_id.as_slice()) {
            ([a], []) => (*a).clone(),
            ([], [b]) => (*b).clone(),
            ([a], [b]) if a == b => (*a).clone(),
            ([], []) => {
                if bare.starts_with("file.") || bare.starts_with("formula.") {
                    out.insert(h.clone(), None);
                    continue;
                }
                if !keys.iter().any(|k| k == bare) {
                    problems.push(Msg::ApplyUnknownColumn.fill(&[h]));
                    continue;
                }
                bare.to_string()
            }
            _ => {
                problems.push(Msg::ApplyAmbiguousColumn.fill(&[h]));
                continue;
            }
        };
        let id = (!id.starts_with("file.") && !id.starts_with("formula.")).then_some(id);
        // 2つの見出しが同じ列に当たる(`status` と `note.status`)なら、どちらを当てるか決められない。
        if let Some(i) = &id {
            if out.values().any(|x: &Option<String>| x.as_ref() == Some(i)) {
                problems.push(Msg::ApplyAmbiguousColumn.fill(&[h]));
                continue;
            }
        }
        out.insert(h.clone(), id);
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

/// 列の型の入り方(画面の入力と同じ)。
fn entry_of(kind: Kind) -> Entry {
    match kind {
        Kind::Number => Entry::Number,
        Kind::Checkbox => Entry::Checkbox,
        Kind::Date => Entry::Date,
        Kind::DateTime => Entry::DateTime,
        Kind::Text | Kind::List | Kind::Recurrence => Entry::Text,
    }
}

/// 文字を列の型で読む。日付は `YYYY-MM-DD`(日時は時刻つき)だけ(`+3` のような今日からの日数は、
/// 当てる日で値が変わるので読まない)。
fn text_value(s: &str, kind: Kind, today: i64, fmt: &DateFormat) -> Result<NewValue, String> {
    let t = s.trim();
    // routine.rule-type-writes: 繰り返しの決まりの列には、読めない決まりを書かない(打ったままの文字で書く)。
    if kind == Kind::Recurrence && !t.is_empty() && mdgrid::recurrence::Rule::parse(t).is_none() {
        return Err(Msg::RuleWriteBad.fill(&[&t]));
    }
    if matches!(kind, Kind::Date | Kind::DateTime)
        && !t.is_empty()
        && types::parse_date(t).is_none()
        && !(kind == Kind::DateTime && types::fits(Kind::DateTime, &Value::Str(t.into())))
    {
        return Err(Msg::ApplyDateForm.fill(&[&t]));
    }
    parse(entry_of(kind), s, today, fmt)
}

/// 今の値が CSV のリストの欄から元に戻せる形か(要素に `, ` や前後の空白があると、分けると別の要素になる)。
fn list_round_trips(v: Option<&Value>) -> bool {
    match v {
        Some(Value::List(items)) => items.iter().all(|x| match x {
            Value::Str(s) => !s.contains(", ") && s.trim() == s,
            _ => true,
        }),
        _ => true,
    }
}

/// セルの値を列の型で書く値にする(画面の入力と同じ読み方)。
pub(crate) fn to_value(
    cell: &Cell,
    kind: Kind,
    cur: Option<&Value>,
    today: i64,
    fmt: &DateFormat,
) -> Result<NewValue, String> {
    match cell {
        Cell::Text(s) if kind == Kind::List || matches!(cur, Some(Value::List(_))) => {
            if !list_round_trips(cur) {
                return Err(Msg::ApplyListAmbiguous.text().into());
            }
            let items: Vec<String> = s
                .split(", ")
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(String::from)
                .collect();
            // 要素を全部外すのは空のリスト(書き戻しが `key:` と書く。CE-19)。
            Ok(NewValue::List(items))
        }
        Cell::Text(s) => text_value(s, kind, today, fmt),
        Cell::Json(v) => match v {
            serde_json::Value::Null => Ok(NewValue::Null),
            serde_json::Value::Bool(b) if kind == Kind::Checkbox => Ok(NewValue::Bool(*b)),
            serde_json::Value::Number(n) if kind == Kind::Number => match n.as_i64() {
                Some(i) => Ok(NewValue::Int(i)),
                // i64 に入らない整数は丸めて書かない。
                None if n.is_u64() => Err(Msg::ApplyBigNumber.fill(&[n])),
                None => Ok(NewValue::Float(n.as_f64().unwrap_or(f64::NAN))),
            },
            serde_json::Value::String(s) if kind == Kind::List => Ok(if s.is_empty() {
                NewValue::List(Vec::new())
            } else {
                NewValue::List(vec![s.clone()])
            }),
            // テキストの列の文字はそのまま(空や空白だけの文字も消さない)。
            serde_json::Value::String(s) if kind == Kind::Text => Ok(NewValue::Str(s.clone())),
            serde_json::Value::String(s) => text_value(s, kind, today, fmt),
            serde_json::Value::Array(items) => {
                let strs: Option<Vec<String>> =
                    items.iter().map(|x| x.as_str().map(String::from)).collect();
                match strs {
                    Some(s) if kind == Kind::List || kind == Kind::Text => Ok(NewValue::List(s)),
                    _ => Err(Msg::ApplyNotList.text().into()),
                }
            }
            serde_json::Value::Object(_) => Err(Msg::ApplyNotList.text().into()),
            other => text_value(&other.to_string(), kind, today, fmt),
        },
    }
}

/// 読んだセルが、今の値を `--print` で出したものと同じか(同じなら変えない)。改行は LF にそろえて比べる。
fn unchanged(cell: &Cell, cur: Option<&Value>) -> bool {
    match cell {
        Cell::Text(s) => {
            let now = cur.map(value_plain).unwrap_or_default();
            s.replace("\r\n", "\n") == now.replace("\r\n", "\n")
        }
        Cell::Json(v) => {
            let now = cur.map_or_else(|| "null".into(), value_json);
            serde_json::from_str::<serde_json::Value>(&now).is_ok_and(|n| &n == v)
        }
    }
}

/// 当てた結果: ためた変更と、見つけた理由(1つでもあれば書かない)。
pub(crate) struct Plan {
    pub changes: Changes,
    pub problems: Vec<String>,
    /// 書けない列(`file.*`・`formula.*`)で、今と違う値の直しの数と列の名前(当てずに知らせる)。
    pub ignored: (usize, Vec<String>),
    /// routine.rule-type-writes: 書く繰り返しの決まりの、次の3回の日の行(書いたあとに標準エラーに出す)。
    pub hints: Vec<String>,
}

/// path から行を引いた結果。
pub(crate) enum Found {
    Row(RowId),
    Missing,
    /// 起動の引数のフォルダによって別のノートになる。
    Ambiguous,
}

/// 列 `col` の決まりの `then`(`[rules.<列>.then]`)を、ためる値にする(ai.then-on-write。画面の `App::follow` と同じ
/// 読み方): 入れる文字は雛形の変数(今日・今の時刻・`{uuid}`・`{uid}`)を埋め、入れる先の列の型で読む。空の文字は
/// その列を空にする。型に合わない値は入れない。`minutes` は今の地域の時刻(0時からの分)。
pub(crate) fn follow_of(
    src: &dyn Source,
    then: Option<&mdgrid::rules::Then>,
    today: i64,
    minutes: i64,
    fmt: &DateFormat,
) -> Follow {
    let Some(then) = then else {
        return Follow::new();
    };
    let vars = mdgrid::newnote::Vars {
        today,
        minutes,
        ..Default::default()
    };
    let ids = mdgrid::newnote::Ids::new();
    then.iter()
        .map(|(value, sets)| {
            let cells = sets
                .iter()
                .filter_map(|(c, fill)| {
                    let text = mdgrid::newnote::expand_ids(&fill.text, &vars, &ids);
                    let value = if text.is_empty() {
                        NewValue::Null
                    } else {
                        to_value(&Cell::Text(text), src.kind(c).kind, None, today, fmt).ok()?
                    };
                    Some(FollowCell {
                        col: c.clone(),
                        value,
                        if_empty: fill.if_empty,
                    })
                })
                .collect();
            (value.clone(), cells)
        })
        .collect()
}

/// 読んだ行をためる変更にする。`find` は path から行を引く。`ids` は `header_ids` の結果。
/// `follow` は、列の `then` の一緒に入れる値(ai.then-on-write)。
/// 1つの行では、`then` のある列を先に当て、入力で直に直したセルをあとに当てる(入力の値が勝つ)。
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan(
    src: &dyn Source,
    input: &Input,
    find: &dyn Fn(&str) -> Found,
    ids: &HashMap<String, Option<String>>,
    shown: &dyn Fn(&RowId, &str) -> Option<String>,
    today: i64,
    fmt: &DateFormat,
    follow: &dyn Fn(&str) -> Follow,
    types: &std::collections::BTreeMap<String, Kind>,
) -> Plan {
    let mut changes = Changes::new();
    let mut problems = Vec::new();
    let mut done: HashMap<(RowId, String), usize> = HashMap::new();
    let mut ignored = (0usize, Vec::<String>::new());
    let mut hints = Vec::new();
    // 当てるセル: (ノートが初めて出た順, ノート, 入力の行, 列, 値, その列の一緒に入れる値)。
    let mut sets = Vec::new();
    let mut first_seen: HashMap<RowId, usize> = HashMap::new();
    for r in &input.records {
        let row = match find(&r.path) {
            Found::Row(row) => row,
            Found::Missing => {
                problems.push(Msg::ApplyUnknownPath.fill(&[&r.line, &r.path]));
                continue;
            }
            Found::Ambiguous => {
                problems.push(Msg::ApplyAmbiguousPath.fill(&[&r.line, &r.path]));
                continue;
            }
        };
        // cli.apply-stale-row: 書き出したあとに変わった行は、今と違うセルを1つも書かない(どのセルを直したのか分からない)。
        let stale = r
            .rev
            .as_ref()
            .is_some_and(|rev| *rev != mdgrid::print::row_rev(src, &row));
        let mut told = false;
        for (name, cell) in &r.cells {
            let id = match ids.get(name) {
                Some(Some(id)) => id,
                // 書けない列: 今の表の値と違えば数えて知らせる(当てない)。
                Some(None) => {
                    let bare = name.strip_prefix("note.").unwrap_or(name);
                    if (bare.starts_with("file.") || bare.starts_with("formula."))
                        && !shown_same(shown, &row, bare, cell)
                    {
                        ignored.0 += 1;
                        if !ignored.1.contains(name) {
                            ignored.1.push(name.clone());
                        }
                    }
                    continue;
                }
                None => continue,
            };
            // 同じノートの同じ列は1回だけ(最初に当てた行を理由に出す)。
            let first = *done.entry((row.clone(), id.clone())).or_insert(r.line);
            if first != r.line {
                problems.push(Msg::ApplyDuplicateRow.fill(&[&r.line, &r.path, id, &first]));
                continue;
            }
            let cur = src.get(&row, id);
            // 書き出したまま(同じ)なら変えない。型の読み直しも、読むだけの確かめもしない。
            if unchanged(cell, cur.value.as_ref()) {
                continue;
            }
            if stale {
                if !told {
                    problems.push(Msg::ApplyStale.fill(&[&r.line, &r.path]));
                    told = true;
                }
                continue;
            }
            let ck = src.kind(id);
            // routine.rule-type-writes: 設定の `[types]` で繰り返しの決まりにした列は、読めない決まりを書かない
            // (ほかの型は今までどおりノートと types.json の型で読む)。
            let kind = match types.get(id) {
                Some(Kind::Recurrence) => Kind::Recurrence,
                _ => ck.kind,
            };
            let v = match to_value(cell, kind, cur.value.as_ref(), today, fmt) {
                Ok(v) => v,
                Err(e) => {
                    problems.push(Msg::ApplyBadValue.fill(&[&r.line, &r.path, id, &e]));
                    continue;
                }
            };
            // キーの無いノートに空の値を入れない(キーを足さない)。
            if cur.value.is_none() && (v == NewValue::Null || v == NewValue::List(Vec::new())) {
                continue;
            }
            if let Some(lock) = ck.lock.or(cur.lock) {
                problems.push(Msg::ApplyLocked.fill(&[&r.line, &r.path, id, &lock]));
                continue;
            }
            let order = first_seen.len();
            let at = *first_seen.entry(row.clone()).or_insert(order);
            if let (Kind::Recurrence, NewValue::Str(s)) = (kind, &v) {
                hints.extend(mdgrid::recurrence::next_runs_line(id, s, today));
            }
            sets.push((at, row.clone(), r, id, v, follow(id)));
        }
    }
    // ノートごとに、`then` のある列を先に(ほかの並びは保つ)。あとから当てる入力のセルが、一緒に入れた値に勝つ
    // (同じノートの直しが2行に分かれていても同じ)。
    sets.sort_by_key(|(at, _, _, _, _, f)| (*at, f.is_empty()));
    for (_, row, r, id, v, f) in sets {
        if let Err(s) = changes.set_then(src, &row, id, v, &f) {
            problems.push(Msg::ApplyLocked.fill(&[&r.line, &r.path, id, &s.reason]));
        }
    }
    Plan {
        changes,
        problems,
        ignored,
        hints,
    }
}

/// 書けない列のセルが、今の表(`--print` の素の文字)と同じか。表に無ければ同じとみなす。
fn shown_same(
    shown: &dyn Fn(&RowId, &str) -> Option<String>,
    row: &RowId,
    id: &str,
    cell: &Cell,
) -> bool {
    let Some(now) = shown(row, id) else {
        return true;
    };
    match cell {
        Cell::Text(s) => s.replace("\r\n", "\n") == now.replace("\r\n", "\n"),
        Cell::Json(serde_json::Value::String(s)) => *s == now,
        Cell::Json(serde_json::Value::Null) => now.is_empty(),
        Cell::Json(v) => *v == now,
    }
}

/// 差分の文字(WB-9 と同じ `-`・`+`・前後の文脈)。`label` は行の見せる名前。返すのは (差分, 理由, ファイルの数)。
pub(crate) fn diff_text(
    plan: &Plan,
    src: &dyn Source,
    label: &dyn Fn(&RowId) -> String,
) -> (String, Vec<String>, usize) {
    let mut out = String::new();
    let mut problems = Vec::new();
    let mut files = 0;
    for p in plan.changes.previews(src) {
        match p {
            Ok(p) => {
                files += 1;
                let name = label(&p.row);
                out.push_str(&format!("--- {name}\n+++ {name}\n"));
                for l in diff(&p.before, &p.after) {
                    match l {
                        DiffLine::Same(t) => out.push_str(&format!(" {t}\n")),
                        DiffLine::Del(t) => out.push_str(&format!("-{t}\n")),
                        DiffLine::Add(t) => out.push_str(&format!("+{t}\n")),
                        DiffLine::Gap => out.push_str("@@\n"),
                    }
                }
            }
            Err((row, e)) => problems.push(format!("{}: {}", label(&row), edit_error_text(&e))),
        }
    }
    (out, problems, files)
}

/// `--yes`: 書く。書いた行の名前と、書けなかった行の理由。
pub(crate) fn save(
    plan: &mut Plan,
    src: &mut dyn Source,
    label: &dyn Fn(&RowId) -> String,
) -> (Vec<String>, Vec<String>) {
    let mut saved = Vec::new();
    let mut failed = Vec::new();
    for (row, outcome) in plan.changes.save(src) {
        match outcome {
            Outcome::Saved => saved.push(label(&row)),
            Outcome::Merged => {
                saved.push(label(&row));
                eprintln!("mdgrid: {}", Msg::ApplyMerged.fill(&[&label(&row)]));
            }
            Outcome::Changed => failed.push(Msg::ApplyChangedOutside.fill(&[&label(&row)])),
            Outcome::Failed(e) => failed.push(format!("{}: {}", label(&row), save_error_text(&e))),
        }
    }
    (saved, failed)
}

/// ためる値を案の JSON の値にする(`--print --format json` と同じ形)。
fn new_value_json(v: &NewValue) -> serde_json::Value {
    match v {
        NewValue::Str(s) | NewValue::Date(s) => serde_json::Value::String(s.clone()),
        NewValue::Int(n) => serde_json::Value::from(*n),
        NewValue::Float(f) => serde_json::Value::from(*f),
        NewValue::Bool(b) => serde_json::Value::Bool(*b),
        NewValue::List(items) => serde_json::Value::Array(
            items
                .iter()
                .cloned()
                .map(serde_json::Value::String)
                .collect(),
        ),
        _ => serde_json::Value::Null,
    }
}

/// ai.propose-command: ためた変更のうち、`allowed`(設定 ai.write)に無い列のセルをためる変更から外し、案の直しにして返す。
/// `allowed` に `"*"` があれば全部の列を直に書く(ai.write-columns の既定)。
/// `then` は列の `[rules.<列>.then]`: 案にした列の `then` が入れる先の列は、任せた列でも同じ行では案にする
/// (ai.then-on-write。もとの直しを書かずに、一緒に入れる値だけを書かないため)。
/// 残ったセルが直に書くもの。案の `path` は台帳の根 `root` からのパス(CSV の台帳の行は位置の印つき)。
pub(crate) fn split_proposal(
    plan: &mut Plan,
    src: &dyn Source,
    allowed: &[String],
    then: &BTreeMap<String, mdgrid::rules::Then>,
    root: &std::path::Path,
) -> Vec<mdgrid::proposals::Change> {
    let mut out = Vec::new();
    let all = allowed.iter().any(|a| a == "*");
    let direct = |col: &str| all || allowed.iter().any(|a| a == col);
    for row in plan.changes.rows() {
        let mut set = serde_json::Map::new();
        let mut was = serde_json::Map::new();
        let cells = plan.changes.row_cells(&row);
        // 案にする列の `then` が入れる先の列。
        let held: BTreeSet<&String> = cells
            .iter()
            .filter(|(col, _)| !direct(col))
            .filter_map(|(col, _)| then.get(col))
            .flat_map(|t| t.values().flat_map(|sets| sets.keys()))
            .collect();
        for (col, v) in &cells {
            if direct(col) && !held.contains(col) {
                continue;
            }
            set.insert(col.clone(), new_value_json(v));
            let now = src
                .get(&row, col)
                .value
                .map_or(serde_json::Value::Null, |v| {
                    serde_json::from_str(&value_json(&v)).unwrap_or(serde_json::Value::Null)
                });
            was.insert(col.clone(), now);
            let _ = plan.changes.set_each(src, col, &[(row.clone(), None)]);
        }
        if set.is_empty() {
            continue;
        }
        let (file, at) = src.locate(&row);
        let file = std::fs::canonicalize(&file).unwrap_or(file);
        let rel = file.strip_prefix(root).unwrap_or(&file);
        let path = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
            + &at;
        out.push(mdgrid::proposals::Change { path, set, was });
    }
    out
}
