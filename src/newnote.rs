//! 表から新しいノートを作る(new-note。CE-25・CE-26・CE-27)の核。画面に依存しない。
//!
//! 作る場所と名前の検査(`note_path`)、名前の雛形(`expand_name`)、ビューの絞り込みのうち値が1つに
//! 決まるものを前もって入れる編集にする(`prefill`)、中身を作る(`build`。`writeback::apply(b"", …)` で
//! フロントマターだけを作る。add-frontmatter と同じ書き方)、新しいファイルだけを書く(`create`。
//! `create_new` なので既にあるファイルは変えない。WB-2)。

use crate::config::Config;
use crate::expr::{self, Fixed, Val};
use crate::i18n::Msg;
use crate::settings::{CmpOp, Op, Settings};
use crate::types::{self, Kind};
use crate::views::NativeView;
use crate::writeback::{self, Edit, NewValue};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// 新しいノートの決まり(設定の `[new_note]`、ビューの `[table.view.new_note]`)。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewNote {
    /// 既定のフォルダ(開いたフォルダからの相対。空 = 開いたフォルダ)。
    pub folder: String,
    /// 名前の雛形(`{date}` = 今日)。空が既定。
    pub name: String,
    /// 名前のあとに聞く列の並び。
    pub ask: Vec<String>,
    /// 前もって入れる値(`[new_note.set]` の 列 = 値)。
    pub set: Vec<(String, NewValue)>,
    /// CE-27: 空では作らない列。
    pub required: Vec<String>,
    /// CE-27: 窓に出さずに値だけ入れる列(作成日など。CE-32)。
    pub hidden: Vec<String>,
    /// CE-32: 本文の雛形のファイル(開いたフォルダからの相対。空なら本文なし)。
    pub body: String,
    /// CE-33: 作り方(`editor` なら名前だけを聞いて作り、すぐエディタで開く。ほかは窓)。
    pub mode: String,
    /// cell-edit.new-note-name-head: 名前の雛形を埋めた文字の見せ方(`hide` なら名前の欄に出さずに付ける。
    /// ほか(空・`show`)は欄に入れて出す)。
    pub name_head: String,
}

impl NewNote {
    /// 設定の `[new_note]` と views.toml の `[table.view.new_note]` で知っている項目(読み書きの全部で使う)。
    pub const KEYS: &'static [&'static str] = &[
        "mode",
        "folder",
        "name",
        "name_head",
        "ask",
        "required",
        "hidden",
        "body",
        "set",
    ];

    /// CE-33: エディタで作るか。
    pub fn editor(&self) -> bool {
        self.mode == "editor"
    }

    /// cell-edit.new-note-name-head: 名前の雛形を埋めた文字を、名前の欄に出さずに付けるか。
    pub fn hide_head(&self) -> bool {
        self.name_head == "hide"
    }
}

/// CE-32: 雛形の変数の値。
#[derive(Clone, Debug, Default)]
pub struct Vars {
    /// 今日(1970-01-01 からの日数)。
    pub today: i64,
    /// 今の地域の時刻(0時からの分)。
    pub minutes: i64,
    /// 窓で決めた名前(`.md` なし)。
    pub name: String,
    /// 作る場所のフォルダ(開いたフォルダからの相対。根なら空)。
    pub folder: String,
}

/// 1つのノートの `{uuid}`・`{uid}` の値。名前の雛形・前もって入れる値・本文の雛形で同じ値を使う
/// (形は仮決め: tbd~id-variable-forms)。
#[derive(Clone, Debug, Default)]
pub struct Ids {
    /// 版4の UUID(小文字の16進を 8-4-4-4-12 に区切った36字)。
    pub uuid: String,
    /// 英小文字で始まる、数字と英小文字の8字(頭を字にするのは、YAML で数に読まれないため)。
    pub uid: String,
}

impl Ids {
    /// OS の乱数から新しく作る。乱数を取れなければ空(変数は文字のまま残る)。
    pub fn new() -> Ids {
        let mut b = [0u8; 16];
        if getrandom::fill(&mut b).is_err() {
            return Ids::default();
        }
        b[6] = (b[6] & 0x0f) | 0x40;
        b[8] = (b[8] & 0x3f) | 0x80;
        let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
        let uuid = format!(
            "{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        );
        const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
        let mut uid = String::new();
        while uid.len() < 8 {
            let mut r = [0u8; 16];
            if getrandom::fill(&mut r).is_err() {
                return Ids::default();
            }
            for x in r {
                // 偏りを避けて、範囲の外の値は捨てる(頭の1字は英字の26、残りは36)。
                let n = if uid.is_empty() { 26 } else { 36 };
                if uid.len() < 8 && (x as usize) < 256 / n * n {
                    uid.push(CHARS[x as usize % n] as char);
                }
            }
        }
        Ids { uuid, uid }
    }
}

/// CE-32: 雛形の変数を埋める: `{date}`・`{date:形}`・`{date+N}`・`{date-N}`・`{time}`・`{now}`・`{weekday}`・
/// `{name}`・`{folder}`・`{uuid}`・`{uid}`。知らない変数と読めない形は文字のまま残す。
pub fn expand(s: &str, v: &Vars) -> String {
    expand_ids(s, v, &Ids::default())
}

/// `expand` と同じで、`{uuid}`・`{uid}` をそのノートの値 `ids` で埋める(空の値なら文字のまま残す)。
pub fn expand_ids(s: &str, v: &Vars, ids: &Ids) -> String {
    expand_with(s, |var| var_value(var, v, ids))
}

/// `{変数}` を `value` の返す文字に置き換える。None の変数と閉じていない `{` は文字のまま残す。
fn expand_with(s: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let Some(j) = after.find('}') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let var = &after[..j];
        if let Some(text) = value(var) {
            out.push_str(&text);
        } else {
            out.push('{');
            out.push_str(var);
            out.push('}');
        }
        rest = &after[j + 1..];
    }
    out.push_str(rest);
    out
}

fn var_value(var: &str, v: &Vars, ids: &Ids) -> Option<String> {
    let hm = format!("{:02}:{:02}", v.minutes / 60, v.minutes % 60);
    Some(match var {
        "date" => types::format_date(v.today),
        "time" => hm,
        "now" => format!("{}T{hm}", types::format_date(v.today)),
        "name" => v.name.clone(),
        "folder" => v.folder.clone(),
        "uuid" if !ids.uuid.is_empty() => ids.uuid.clone(),
        "uid" if !ids.uid.is_empty() => ids.uid.clone(),
        "weekday" => {
            // 1970-01-01 は木曜。
            let k = (v.today + 4).rem_euclid(7) as usize;
            let names = [
                Msg::WdSun,
                Msg::WdMon,
                Msg::WdTue,
                Msg::WdWed,
                Msg::WdThu,
                Msg::WdFri,
                Msg::WdSat,
            ];
            names[k].text().to_string()
        }
        _ => {
            if let Some(f) = var.strip_prefix("date:") {
                return types::DateFormat::parse(f).ok().map(|f| f.format(v.today));
            }
            let (sign, n) = if let Some(n) = var.strip_prefix("date+") {
                (1, n)
            } else {
                (-1, var.strip_prefix("date-")?)
            };
            let n: i64 = n.trim().parse().ok()?;
            types::format_date(v.today + sign * n)
        }
    })
}

/// CE-32: 入れる値の文字の部分の変数を埋める(リストは要素ごと)。
pub fn expand_value(value: &NewValue, v: &Vars) -> NewValue {
    expand_value_ids(value, v, &Ids::default())
}

/// `expand_value` と同じで、`{uuid}`・`{uid}` をそのノートの値 `ids` で埋める。
pub fn expand_value_ids(value: &NewValue, v: &Vars, ids: &Ids) -> NewValue {
    match value {
        NewValue::Str(s) => NewValue::Str(expand_ids(s, v, ids)),
        NewValue::Date(s) => NewValue::Date(expand_ids(s, v, ids)),
        NewValue::List(items) => {
            NewValue::List(items.iter().map(|s| expand_ids(s, v, ids)).collect())
        }
        other => other.clone(),
    }
}

/// TOML の値 → 入れる値。文字列・整数・小数・真偽・日付(TOML の日付と日時。時差つきは断る)・
/// 文字列か数か真偽の並び(リスト)。表と入れ子の並びは None。
pub(crate) fn value_from_toml(v: &toml::Value) -> Option<NewValue> {
    Some(match v {
        toml::Value::String(s) => NewValue::Str(s.clone()),
        toml::Value::Integer(n) => NewValue::Int(*n),
        toml::Value::Float(f) => NewValue::Float(*f),
        toml::Value::Boolean(b) => NewValue::Bool(*b),
        toml::Value::Datetime(d) => {
            if d.date.is_none() || d.offset.is_some() {
                return None;
            }
            NewValue::Date(d.to_string())
        }
        toml::Value::Array(items) => NewValue::List(
            items
                .iter()
                .map(|x| match x {
                    toml::Value::String(s) => Some(s.clone()),
                    toml::Value::Integer(n) => Some(n.to_string()),
                    toml::Value::Float(f) => Some(f.to_string()),
                    toml::Value::Boolean(b) => Some(b.to_string()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?,
        ),
        toml::Value::Table(_) => return None,
    })
}

/// 入れる値 → TOML の値。Null は TOML に無いので空の並び(どちらも `key:` と書く。CE-19)。
fn value_to_toml(v: &NewValue) -> toml::Value {
    match v {
        NewValue::Null => toml::Value::Array(Vec::new()),
        NewValue::Str(s) => toml::Value::String(s.clone()),
        NewValue::Bool(b) => toml::Value::Boolean(*b),
        NewValue::Int(n) => toml::Value::Integer(*n),
        NewValue::Float(f) => toml::Value::Float(*f),
        NewValue::List(items) => {
            toml::Value::Array(items.iter().cloned().map(toml::Value::String).collect())
        }
        // 秒の無い日時(`…T09:00`)は秒を補って TOML の日時にする。
        NewValue::Date(s) => match s
            .parse::<toml::value::Datetime>()
            .or_else(|_| format!("{s}:00").parse::<toml::value::Datetime>())
        {
            Ok(d) => toml::Value::Datetime(d),
            Err(_) => toml::Value::String(s.clone()),
        },
        // 新しいノートの決まりにキーの名前の変更・削除は無い(CE-29 は表の操作だけ)。
        NewValue::RenameKey(_) | NewValue::DeleteKey => toml::Value::Array(Vec::new()),
    }
}

impl NewNote {
    /// views.toml の表から読む。serde を通すと TOML の日付が文字列に崩れるので、views の読み込みはこちらを
    /// 使う(TOML の値をそのまま value_from_toml に渡す)。書けない列・重なりは捨てる(警告は check_view)。
    pub(crate) fn from_toml(v: &toml::Value) -> Result<NewNote, String> {
        let t = v.as_table().ok_or(Msg::NewNoteNotTable.text())?;
        let text = |k: &str| match t.get(k) {
            None => Ok(String::new()),
            Some(toml::Value::String(s)) => Ok(s.clone()),
            Some(_) => Err(Msg::NewNoteNotString.fill(&[&k])),
        };
        let mut n = NewNote {
            folder: text("folder")?,
            name: text("name")?,
            body: text("body")?,
            mode: text("mode")?,
            // 知らない値は既定(欄に出す)として読む(警告は設定の読み込み profile.rs が出す)。
            name_head: text("name_head")
                .ok()
                .filter(|s| s == "hide" || s == "show")
                .unwrap_or_default(),
            ..NewNote::default()
        };
        for (key, out) in [("required", &mut n.required), ("hidden", &mut n.hidden)] {
            if let Some(a) = t.get(key) {
                let a = a.as_array().ok_or(Msg::NewNoteAskNotArray.text())?;
                for c in a {
                    let c = c.as_str().ok_or(Msg::NewNoteAskNonString.text())?;
                    if !not_a_key(c) && !out.iter().any(|x| x == c) {
                        out.push(c.to_string());
                    }
                }
            }
        }
        if let Some(a) = t.get("ask") {
            let a = a.as_array().ok_or(Msg::NewNoteAskNotArray.text())?;
            for c in a {
                let c = c.as_str().ok_or(Msg::NewNoteAskNonString.text())?;
                if !not_a_key(c) && !n.ask.iter().any(|x| x == c) {
                    n.ask.push(c.to_string());
                }
            }
        }
        if let Some(s) = t.get("set") {
            let s = s.as_table().ok_or(Msg::NewNoteSetNotTable.text())?;
            for (k, v) in s {
                let v = value_from_toml(v).ok_or_else(|| Msg::NewNoteSetBadValue.fill(&[k]))?;
                if !not_a_key(k) {
                    n.set.push((k.clone(), v));
                }
            }
        }
        Ok(n)
    }

    /// views.toml に書く表(TOML の日付は本物の日付の値のまま)。`toml::Value::try_from` は日付を内部の表に
    /// してしまうので、views の保存はこちらを使う。
    pub(crate) fn to_toml(&self) -> toml::Value {
        let mut t = toml::Table::new();
        if !self.folder.is_empty() {
            t.insert("folder".into(), toml::Value::String(self.folder.clone()));
        }
        if !self.name.is_empty() {
            t.insert("name".into(), toml::Value::String(self.name.clone()));
        }
        if !self.ask.is_empty() {
            let ask = self.ask.iter().cloned().map(toml::Value::String).collect();
            t.insert("ask".into(), toml::Value::Array(ask));
        }
        for (key, cols) in [("required", &self.required), ("hidden", &self.hidden)] {
            if !cols.is_empty() {
                let a = cols.iter().cloned().map(toml::Value::String).collect();
                t.insert(key.into(), toml::Value::Array(a));
            }
        }
        if !self.body.is_empty() {
            t.insert("body".into(), toml::Value::String(self.body.clone()));
        }
        if !self.mode.is_empty() {
            t.insert("mode".into(), toml::Value::String(self.mode.clone()));
        }
        if !self.name_head.is_empty() {
            t.insert(
                "name_head".into(),
                toml::Value::String(self.name_head.clone()),
            );
        }
        if !self.set.is_empty() {
            let set = self
                .set
                .iter()
                .map(|(k, v)| (k.clone(), value_to_toml(v)))
                .collect();
            t.insert("set".into(), toml::Value::Table(set));
        }
        toml::Value::Table(t)
    }
}

/// ask・set に書けない列(ノートのキーでない `file.*`・`formula.*` と空)か。
pub fn not_a_key(col: &str) -> bool {
    col.trim().is_empty() || col.starts_with("file.") || col.starts_with("formula.")
}

/// views.toml の表の形(NewValue に serde が無いので、set は TOML の表で持つ)。
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Raw {
    #[serde(skip_serializing_if = "String::is_empty")]
    folder: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ask: Vec<String>,
    #[serde(skip_serializing_if = "toml::Table::is_empty")]
    set: toml::Table,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    required: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hidden: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    body: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    mode: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    name_head: String,
}

impl Serialize for NewNote {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Raw {
            folder: self.folder.clone(),
            name: self.name.clone(),
            ask: self.ask.clone(),
            required: self.required.clone(),
            hidden: self.hidden.clone(),
            body: self.body.clone(),
            mode: self.mode.clone(),
            name_head: self.name_head.clone(),
            set: self
                .set
                .iter()
                .map(|(k, v)| (k.clone(), value_to_toml(v)))
                .collect(),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for NewNote {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(d)?;
        let mut set = Vec::with_capacity(raw.set.len());
        for (k, v) in raw.set {
            let v = value_from_toml(&v)
                .ok_or_else(|| serde::de::Error::custom(Msg::NewNoteSetBadValue.fill(&[&k])))?;
            if !not_a_key(&k) {
                set.push((k, v));
            }
        }
        // 書けない列と重なりは捨てる(警告は views の check_view が出す)。
        let mut ask: Vec<String> = Vec::with_capacity(raw.ask.len());
        for c in raw.ask {
            if !not_a_key(&c) && !ask.contains(&c) {
                ask.push(c);
            }
        }
        let keys = |v: Vec<String>| {
            let mut out: Vec<String> = Vec::new();
            for c in v {
                if !not_a_key(&c) && !out.contains(&c) {
                    out.push(c);
                }
            }
            out
        };
        Ok(NewNote {
            folder: raw.folder,
            name: raw.name,
            ask,
            set,
            required: keys(raw.required),
            hidden: keys(raw.hidden),
            body: raw.body,
            mode: raw.mode,
            name_head: raw.name_head,
        })
    }
}

/// ビューに new_note があればそれ、無ければ設定の new_note(CE-26・CE-27。範囲の重ねは SR-44 の profile::resolve)。
pub fn rule_for(config: &Config, view: Option<&NativeView>) -> NewNote {
    view.and_then(|v| v.new_note.clone())
        .unwrap_or_else(|| config.resolved().new_note)
}

/// 名前の雛形の日付の変数(`{date}`・`{date:形}`・`{date+N}`・`{date-N}`・`{weekday}`)を今日(1970-01-01 からの
/// 日数)で埋める(CE-27・CE-32)。`{time}`・`{now}`(名前に書けない `:` が入る)と `{name}`・`{folder}`(名前を
/// 決める前で値が無い)、知らない変数は文字のまま残す(仮決め: tbd~name-template-other-vars)。
pub fn expand_name(template: &str, today: i64) -> String {
    expand_name_ids(template, today, &Ids::default())
}

/// `expand_name` と同じで、`{uuid}`・`{uid}` をそのノートの値 `ids` で埋める。
/// cell-edit.new-note-name-head・cli.new-note-name-head: `name_head = "hide"` のとき、名前の雛形を埋めた頭(名前の
/// 欄に出さずに、打った名前の前に付ける文字)。`"hide"` でないときと、`/` を含む頭(欄に出す)は空。
pub fn hidden_head(rule: &NewNote, today: i64, ids: &Ids) -> String {
    if !rule.hide_head() {
        return String::new();
    }
    let text = expand_name_ids(&rule.name, today, ids);
    if text.contains('/') {
        String::new()
    } else {
        text
    }
}

/// cell-edit.new-note-name-head・cli.new-note-name-head: 打った名前 `typed` に、隠している頭 `head` を付けた名前。
/// 頭は最後の名前の部分に付ける。空の名前と、`note_name` に当たる頭を自分で打った名前には付けない。
pub fn attach_head(head: &str, typed: &str, note_name: Option<crate::display::NoteName>) -> String {
    if head.is_empty() || typed.trim().is_empty() {
        return typed.to_string();
    }
    let t = typed.trim();
    let (dir, base) = match t.rsplit_once('/') {
        Some((d, b)) => (format!("{d}/"), b),
        None => (String::new(), t),
    };
    let own = note_name.is_some_and(|re| re.apply(base) != base);
    if base.is_empty() || own {
        return typed.to_string();
    }
    format!("{dir}{head}{base}")
}

pub fn expand_name_ids(template: &str, today: i64, ids: &Ids) -> String {
    let v = Vars {
        today,
        ..Vars::default()
    };
    expand_with(template, |var| match var {
        "time" | "now" | "name" | "folder" => None,
        _ => var_value(var, &v, ids),
    })
}

/// Obsidian がファイルとフォルダの名前に許さない文字(`\` も)。
const BAD_CHARS: &[char] = &['#', '|', '^', '[', ']', ':', '*', '?', '"', '<', '>', '\\'];

/// 相対のパスを `/` で部品に分け、部品ごとに前後の空白を除く。除いたあとの `.` と空の部品は飛ばす。
/// `..`・絶対パス・制御文字・Obsidian が許さない文字・`.` で始まる部品(`.obsidian`・`.git`・`.trash` など
/// 読み込みで飛ばすフォルダを含む)は Err。
fn rel_parts(s: &str, what: Msg) -> Result<Vec<&str>, String> {
    let what = what.text();
    if s.chars().any(char::is_control) {
        return Err(Msg::NewNoteControl.fill(&[&what]));
    }
    if s.trim_start().starts_with('/') || Path::new(s.trim()).is_absolute() {
        return Err(Msg::NewNoteAbsolute.fill(&[&what]));
    }
    if let Some(c) = s.chars().find(|c| BAD_CHARS.contains(c)) {
        return Err(Msg::NewNoteBadChar.fill(&[&what, &c]));
    }
    let mut parts = Vec::new();
    for p in s.split('/').map(str::trim) {
        match p {
            "" | "." => {}
            ".." => return Err(Msg::NewNoteDotDot.fill(&[&what])),
            p if p.starts_with('.') => return Err(Msg::NewNoteDotPart.fill(&[&what, &p])),
            p => parts.push(p),
        }
    }
    Ok(parts)
}

/// 末尾の `.md`(大文字小文字を区別しない)を除く。
fn strip_md(s: &str) -> &str {
    let n = s.len();
    if n >= 3 && s.is_char_boundary(n - 3) && s[n - 3..].eq_ignore_ascii_case(".md") {
        &s[..n - 3]
    } else {
        s
    }
}

/// 本文の雛形(`[new_note] body`。CE-32)を読む。空なら Ok(None)。雛形は開いたフォルダ(`root`)からの
/// 相対で、その中のファイルだけを読む: 絶対パス・`~`・`..` の部分は断り、記号的なリンクで外に出るものも、
/// 実体の場所で確かめて断る(フォルダの中の印のファイルにも書けるので、外のファイルをノートに写さないため)。
/// 実体の場所を確かめられない(無い・行き先の無いリンク)ものは読まずに理由。読むのは確かめた実体のパス。
/// `.obsidian/templates/…` のような `.` で始まるフォルダは受ける。
pub fn read_body(root: &Path, body: &str) -> Result<Option<String>, String> {
    let real = match body_path(root, body) {
        Ok(Some(real)) => real,
        Ok(None) => return Ok(None),
        Err(e) => {
            // starter.layer-files: 台帳に雛形のファイルが無ければ、印が元にするスターターの同じパスのものを使う。
            let rel = Path::new(body.trim());
            let plain = !rel.is_absolute()
                && rel.components().all(|c| {
                    matches!(
                        c,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                });
            if plain && std::fs::symlink_metadata(root.join(rel)).is_err() {
                if let Some(text) = crate::workspace::starter_file(root, rel) {
                    return Ok(Some(text));
                }
            }
            return Err(e);
        }
    };
    crate::textfile::read_text(&real)
        .map(Some)
        .map_err(|e| Msg::NoteBodyUnreadable.fill(&[&real.display(), &e]))
}

/// `[new_note] body` がフォルダのとき、その直下の `.md` の名前(`.md` なし。名前の順)。フォルダでない・外を指す・
/// 読めないときと、`.md` が1つも無いときは空(cell-edit.body-choose)。
pub fn body_choices(root: &Path, body: &str) -> Vec<String> {
    let Ok(Some(dir)) = body_path(root, body) else {
        return Vec::new();
    };
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "md"))
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_string))
        .collect();
    names.sort();
    names
}

/// `body` のフォルダの中の雛形 `name` の、開いたフォルダからの相対のパス。
pub fn body_choice_path(body: &str, name: &str) -> String {
    format!("{}/{name}.md", body.trim().trim_end_matches('/'))
}

/// 雛形を選ばずに作るときの本文の雛形(開いたフォルダからの相対)。`body` がフォルダなら名前の順で最初の `.md`
/// (cell-edit.body-choose-default・cli.new-note-body-folder)、`.md` が1つも無いフォルダなら空(本文なし)、
/// ほかは `body` のまま。
pub fn default_body(root: &Path, body: &str) -> String {
    match body_choices(root, body).first() {
        Some(first) => body_choice_path(body, first),
        None if matches!(body_path(root, body), Ok(Some(p)) if p.is_dir()) => String::new(),
        None => body.to_string(),
    }
}

/// `read_body` の確かめ: 雛形の実体のパス(開いたフォルダの中にあると確かめたもの)。
pub fn body_path(root: &Path, body: &str) -> Result<Option<PathBuf>, String> {
    let body = body.trim();
    if body.is_empty() {
        return Ok(None);
    }
    let rel = Path::new(body);
    let outside = || Msg::NoteBodyOutside.fill(&[&body]);
    if rel.is_absolute()
        || body.starts_with('~')
        || body.starts_with('/')
        || body.starts_with('\\')
        || rel.components().any(|c| {
            !matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        })
    {
        return Err(outside());
    }
    let path = root.join(rel);
    let unreadable = |e: std::io::Error| Msg::NoteBodyUnreadable.fill(&[&path.display(), &e]);
    let real_root = root.canonicalize().map_err(unreadable)?;
    let real = path.canonicalize().map_err(unreadable)?;
    if !real.starts_with(&real_root) {
        return Err(outside());
    }
    Ok(Some(real))
}

/// 作る場所の検査(CE-25)。root/folder/name に `.md` を補ったパス。`..` で外に出る・絶対パス・空・
/// 制御文字・既にある → Err(理由)。名前の前後の空白は除く。フォルダは作らない。
pub fn note_path(root: &Path, folder: &str, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Msg::NewNoteEmptyName.text().to_string());
    }
    let folder_parts = rel_parts(folder, Msg::NewNoteWhatFolder)?;
    let mut name_parts = rel_parts(name, Msg::NewNoteWhatName)?;
    let Some(last) = name_parts.pop() else {
        return Err(Msg::NewNoteEmptyName.text().to_string());
    };
    if name.trim_end().ends_with('/') {
        return Err(Msg::NewNoteNameIsFolder.text().to_string());
    }
    let stem = strip_md(last).trim();
    if stem.is_empty() {
        return Err(Msg::NewNoteEmptyName.text().to_string());
    }
    let mut path = root.to_path_buf();
    for p in folder_parts.iter().chain(name_parts.iter()) {
        path.push(p);
    }
    path.push(format!("{stem}.md"));
    if std::fs::symlink_metadata(&path).is_ok() {
        return Err(Msg::NewNoteExists.fill(&[&path.display()]));
    }
    Ok(path)
}

/// 文字の値を列の型の値にする。読めなければ None。
pub fn typed(kind: Kind, s: &str) -> Option<NewValue> {
    match kind {
        Kind::Text => (!s.is_empty()).then(|| NewValue::Str(s.to_string())),
        Kind::Number => {
            let t = s.trim();
            if let Ok(n) = t.parse::<i64>() {
                Some(NewValue::Int(n))
            } else {
                t.parse::<f64>()
                    .ok()
                    .filter(|f| f.is_finite())
                    .map(NewValue::Float)
            }
        }
        Kind::Checkbox => match s.trim() {
            "true" => Some(NewValue::Bool(true)),
            "false" => Some(NewValue::Bool(false)),
            _ => None,
        },
        Kind::Date => types::parse_date(s.trim()).map(|_| NewValue::Date(s.trim().to_string())),
        Kind::DateTime => {
            let t = s.trim();
            (!t.is_empty()
                && types::fits(Kind::DateTime, &crate::frontmatter::Value::Str(t.into())))
            .then(|| NewValue::Date(t.to_string()))
        }
        Kind::List => (!s.is_empty()).then(|| NewValue::List(vec![s.to_string()])),
        // routine.rule-type-writes: 繰り返しの決まりの列は、読める決まりだけ(打ったままの文字で書く)。
        Kind::Recurrence => crate::recurrence::Rule::parse(s).map(|_| NewValue::Str(s.to_string())),
    }
}

/// 式の `==` の値。式は型を厳密に比べるので、書いてある型のまま(文字列は Str)にする。日付・日時の列の
/// 文字列だけは日付として書く(読むと日付になるため)。リストの列は `==` では1つに決まらない。
fn typed_val(kind: Kind, v: &Val) -> Option<NewValue> {
    match (kind, v) {
        (Kind::List, _) => None,
        (Kind::Date | Kind::DateTime, Val::Str(s)) => typed(kind, s),
        (_, Val::Str(s)) => (!s.is_empty()).then(|| NewValue::Str(s.clone())),
        (_, Val::Bool(b)) => Some(NewValue::Bool(*b)),
        (_, Val::Num(n)) if n.is_finite() => {
            if n.fract() == 0.0 && n.abs() < 9.0e15 {
                Some(NewValue::Int(*n as i64))
            } else {
                Some(NewValue::Float(*n))
            }
        }
        _ => None,
    }
}

/// 前もって入れる編集に足す。同じ列が既にあれば、どちらもリストなら要素を合わせ、そうでなければ先のまま。
fn push_prefill(out: &mut Vec<Edit>, key: &str, value: NewValue) {
    if not_a_key(key) {
        return;
    }
    match out.iter_mut().find(|e| e.key == key) {
        Some(Edit {
            value: NewValue::List(have),
            ..
        }) => {
            if let NewValue::List(add) = value {
                for x in add {
                    if !have.contains(&x) {
                        have.push(x);
                    }
                }
            }
        }
        Some(_) => {}
        None => out.push(Edit {
            key: key.to_string(),
            value,
        }),
    }
}

/// 絞り込み(設定の条件と式の文字列)のうち値が1つに決まるものを、前もって入れる編集にする(CE-25)。
/// 設定の条件: Keep の値が1つ(リストの列はその要素1つのリスト)・Cmp の `==`。式: `&&` でつないだ項の
/// `列 == 値`(書いてある型のまま。日付・日時の列は日付)・`列.contains("値")`(リストの列だけ)・
/// `file.hasTag("x")`(tags の列)。列の型は kinds(無い列は Text)。
pub fn prefill(
    settings: &Settings,
    filters_expr: &[String],
    kinds: &HashMap<String, Kind>,
) -> Vec<Edit> {
    let kind = |c: &str| kinds.get(c).copied().unwrap_or(Kind::Text);
    let mut out = Vec::new();
    for c in &settings.filters {
        let k = kind(&c.col);
        let v = match &c.op {
            Op::Keep(vs) if vs.len() == 1 => vs[0].as_deref().and_then(|s| typed(k, s)),
            Op::Cmp(CmpOp::Eq, s) if k != Kind::List => typed(k, s.trim()),
            _ => None,
        };
        if let Some(v) = v {
            push_prefill(&mut out, &c.col, v);
        }
    }
    for src in filters_expr {
        let Ok(e) = expr::parse(src) else {
            continue;
        };
        for f in e.fixed_values() {
            let (col, v) = match f {
                Fixed::Eq(col, v) => {
                    let v = typed_val(kind(&col), &v);
                    (col, v)
                }
                Fixed::Contains(col, s) => {
                    let v = (kind(&col) == Kind::List && !s.is_empty())
                        .then(|| NewValue::List(vec![s]));
                    (col, v)
                }
                // 印のビューの `where` の値1つ: リストの列はその要素1つのリスト、ほかの列はその値。
                Fixed::Has(col, v) => {
                    let v = if kind(&col) == Kind::List {
                        match &v {
                            expr::Val::Str(s) if !s.is_empty() => {
                                Some(NewValue::List(vec![s.clone()]))
                            }
                            _ => None,
                        }
                    } else {
                        typed_val(kind(&col), &v)
                    };
                    (col, v)
                }
                // Obsidian の file.hasTag はフロントマターの tags の列を見る。
                Fixed::Tag(t) => ("tags".to_string(), Some(NewValue::List(vec![t]))),
                // フォルダは値でなく作る場所(view_folder)。
                Fixed::Folder(_) => continue,
            };
            if let Some(v) = v {
                push_prefill(&mut out, &col, v);
            }
        }
    }
    out
}

/// 式の絞り込みの `file.inFolder("x")`(`&&` でつないだ項)のうち一番深いフォルダ(ルートフォルダから)。
/// 新しいノートをそこに作れば、作った行がビューに残る(CE-25)。無ければ None。
pub fn view_folder(filters_expr: &[String]) -> Option<String> {
    filters_expr
        .iter()
        .filter_map(|src| expr::parse(src).ok())
        .flat_map(|e| e.fixed_values())
        .filter_map(|f| match f {
            Fixed::Folder(d) => Some(d),
            _ => None,
        })
        .max_by_key(|d| d.split('/').count())
}

/// 聞いた値が空(Null・空白だけの文字列・空のリスト)か。
fn is_empty_answer(v: &NewValue) -> bool {
    match v {
        NewValue::Null => true,
        NewValue::Str(s) => s.trim().is_empty(),
        NewValue::List(items) => items.is_empty(),
        _ => false,
    }
}

/// 新しいノートの中身(CE-25・CE-26)。絞り込みの値 → 設定の set(絞り込みに同じ列があれば絞り込みが先)
/// → 聞いた値(同じ列があれば聞いた値で置き換える。空ならその列は書かない: 絞り込みと set の値も外す)。本文は空。値が1つも無ければ空のファイル。
pub fn build(rule: &NewNote, prefill: &[Edit], answers: &[Edit]) -> Result<Vec<u8>, String> {
    let mut edits: Vec<Edit> = Vec::new();
    for e in prefill {
        if !edits.iter().any(|x| x.key == e.key) {
            edits.push(e.clone());
        }
    }
    for (k, v) in &rule.set {
        if !edits.iter().any(|x| &x.key == k) {
            edits.push(Edit {
                key: k.clone(),
                value: v.clone(),
            });
        }
    }
    for e in answers {
        // CE-26: 聞いて空のまま進めた列は書かない(前もって入れる値があっても外す)。
        if is_empty_answer(&e.value) {
            edits.retain(|x| x.key != e.key);
            continue;
        }
        match edits.iter_mut().find(|x| x.key == e.key) {
            Some(x) => x.value = e.value.clone(),
            None => edits.push(e.clone()),
        }
    }
    if let Some(e) = edits.iter().find(|e| e.key.trim().is_empty()) {
        return Err(Msg::NewNoteEmptyKey.fill(&[&format!("{:?}", e.value)]));
    }
    writeback::apply(b"", &edits).map_err(|e| match e {
        writeback::EditError::Newline => Msg::NewNoteNewline.text().to_string(),
        writeback::EditError::NotEditable(m) => Msg::NewNoteNotEditable.fill(&[&m]),
        e => Msg::NewNoteCannotBuild.fill(&[&format!("{e:?}")]),
    })
}

/// CE-26・CE-32: 窓の答えと雛形の変数・本文の雛形から作る中身。前もって入れる値(絞り込み・set・hidden)の
/// 文字の変数を埋め(`vars`)、`body` があればその中身の変数を埋めてフロントマターの後ろに書く。
pub fn build_with(
    rule: &NewNote,
    prefill: &[Edit],
    answers: &[Edit],
    vars: &Vars,
    body: Option<&str>,
) -> Result<Vec<u8>, String> {
    build_with_ids(rule, prefill, answers, vars, &Ids::default(), body)
}

/// `build_with` と同じで、`{uuid}`・`{uid}` をそのノートの値 `ids` で埋める。
pub fn build_with_ids(
    rule: &NewNote,
    prefill: &[Edit],
    answers: &[Edit],
    vars: &Vars,
    ids: &Ids,
    body: Option<&str>,
) -> Result<Vec<u8>, String> {
    let mut r = rule.clone();
    for (_, v) in &mut r.set {
        *v = expand_value_ids(v, vars, ids);
    }
    let prefill: Vec<Edit> = prefill
        .iter()
        .map(|e| Edit {
            key: e.key.clone(),
            value: expand_value_ids(&e.value, vars, ids),
        })
        .collect();
    let mut out = build(&r, &prefill, answers)?;
    if let Some(b) = body {
        out.extend_from_slice(expand_ids(b, vars, ids).as_bytes());
    }
    Ok(out)
}

/// 下のフォルダを作り、create_new で書く(CE-25・WB-2)。既にあれば Err で、そのファイルは変えない。
/// 書き込みの途中で失敗したら、作ったファイルを消す。
pub fn create(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let r = f.write_all(bytes).and_then(|()| f.sync_all());
    if r.is_err() {
        drop(f);
        let _ = std::fs::remove_file(path);
    }
    r
}

#[cfg(test)]
#[path = "test_newnote_unit.rs"]
mod tests;

#[cfg(test)]
#[path = "test_note_templates_unit.rs"]
mod test_note_templates;
