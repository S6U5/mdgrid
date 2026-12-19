//! 列の決まりと問題の判定(CE-36・CV-9・NV-30・CLI-23)。形は docs/design.md の「型と決まりの問題」。
//!
//! 「問題」は、列の型に合わない値(CV-2)と、決まり(`[rules.<列>]` の `required`・`values`)に合わない値。
//! 判定はここ1か所にあり、画面(セルの印・跳ぶ・数・絞る)と `--check` が同じ判定を使う。

use crate::frontmatter::Value;
use crate::i18n::Msg;
use crate::source::{RowId, Source};
use crate::types::{self, Kind};
use std::collections::BTreeMap;

/// 1つの列の決まり(範囲を重ねたあと)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rule {
    /// 真なら、キーが無い・null・空の文字列・空のリストを違反とする。
    pub required: bool,
    /// 選べる値。値の文字(リストなら各要素の文字)がこのどれかでなければ違反。None は決まりなし。
    pub values: Option<Vec<String>>,
}

/// `[rules.<列>.then]` の中身: その列をある値に直したとき、同じ行に一緒に入れる値。値 → (列 → 入れる値)。
/// 重ねたあとの値は `Resolved.then`(列 → Then)にある。
pub type Then = BTreeMap<String, BTreeMap<String, Fill>>;

/// `then` の1つの入れる値(cell-edit.then-set・cell-edit.then-if-empty)。設定には文字 `"{date}"` か、表
/// `{ value = "{date}", if_empty = true }` で書く。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Fill {
    /// 入れる文字(雛形の変数を書ける。空ならその列を空にする)。
    pub text: String,
    /// 真なら、入れる先の列が空(キーが無い・null・空の文字列・空のリスト)のときだけ入れる。
    pub if_empty: bool,
}

impl Fill {
    /// 文字の形(いつも入れる)。
    pub fn text(text: &str) -> Fill {
        Fill {
            text: text.to_string(),
            if_empty: false,
        }
    }
}

/// `[rules.<列>] icons`・`labels` の中身: 値 → 字か見せる名前(navigation.group-values-icon)。重ねたあとの値は
/// `Resolved.icons`・`Resolved.labels`(列 → Names)にある。
pub type Names = BTreeMap<String, String>;

/// 1つの範囲に書いた決まり(書いた項目だけ。狭い範囲が項目ごとに勝つ。SR-44)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuleLayer {
    pub required: Option<bool>,
    pub values: Option<Vec<String>>,
    /// 書けば、広い範囲の `then` に丸ごと代わる。
    pub then: Option<Then>,
    /// まとまりの見出しとカンバンのレーンの題に出す字(navigation.group-values-icon)。書けば丸ごと代わる。
    pub icons: Option<Names>,
    /// まとまりの見出しとカンバンのレーンの題に出す名前(navigation.group-values-icon)。書けば丸ごと代わる。
    pub labels: Option<Names>,
    /// 値を直すときの候補の出し方(cell-edit.candidates-sort・-where)。書けば丸ごと代わる。
    pub candidates: Option<Cands>,
}

/// `[rules.<列>.candidates]`: 値を直すときの候補の並べ方と絞り(cell-edit.candidates-sort・cell-edit.candidates-where)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cands {
    /// 並べ方。None なら、リンクの列は名前の順、値の列は多く使われている順。
    pub sort: Option<CandSort>,
    /// 候補にするノートの条件(ビューの `where` と同じ形: 列 → 値のどれか。列どうしは全部)。
    pub where_: Vec<(String, Vec<String>)>,
}

/// `where`(列 → 値のどれか。列どうしは全部)に、値を引く `get` の行が当たるか(候補の出し方と `runs` の `where`)。
/// リストの値は要素のどれかが値のどれかなら当たり、値の無い列は当たらない。列の名前の頭の `note.` は外して引く。
pub fn where_matches(
    where_: &[(String, Vec<String>)],
    get: impl Fn(&str) -> Option<crate::source::Value>,
) -> bool {
    use crate::source::Value;
    let text = |v: &Value| match v {
        Value::Str(s) => Some(s.clone()),
        Value::Int(n) => Some(n.to_string()),
        Value::Float(f) => Some(f.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    where_.iter().all(|(col, vals)| {
        let key = col.strip_prefix("note.").unwrap_or(col);
        match get(key) {
            Some(Value::List(items)) => items.iter().filter_map(text).any(|t| vals.contains(&t)),
            Some(v) => text(&v).is_some_and(|t| vals.contains(&t)),
            None => false,
        }
    })
}

/// 候補の並べ方(cell-edit.candidates-sort)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandSort {
    /// 名前の順。
    Name,
    /// 多く使われている順(リンクの列はそのノートを指すノートの数、値の列はその値を持つノートの数)。
    Count,
    /// 最近直した順(リンクの列は行き先のノートの、値の列はその値を持つノートの一番新しい更新の日時)。
    Recent,
}

impl CandSort {
    /// 設定に書ける名前。
    pub const NAMES: [&'static str; 3] = ["name", "count", "recent"];

    pub fn parse(s: &str) -> Option<CandSort> {
        match s {
            "name" => Some(CandSort::Name),
            "count" => Some(CandSort::Count),
            "recent" => Some(CandSort::Recent),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            CandSort::Name => "name",
            CandSort::Count => "count",
            CandSort::Recent => "recent",
        }
    }
}

impl RuleLayer {
    /// 広い範囲の決まり `r` に重ねる。
    pub fn apply(&self, r: &mut Rule) {
        if let Some(b) = self.required {
            r.required = b;
        }
        if let Some(v) = &self.values {
            r.values = Some(v.clone());
        }
    }
}

/// 問題の理由(CV-9)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// 列の型に合わない(CV-2)。
    Type(Kind),
    /// routine.rule-type-check: 繰り返しの決まりの列の、読めない決まり(値)。
    Rule(String),
    /// 必須のキーが無い(空)。
    Required,
    /// 選べる値ではない。
    NotAllowed,
}

impl Reason {
    /// 今の言語の理由の文。
    pub fn text(&self) -> String {
        match self {
            Reason::Type(k) => Msg::ProblemType.fill(&[&kind_label(*k)]),
            Reason::Rule(v) => Msg::ProblemRule.fill(&[v]),
            Reason::Required => Msg::ProblemRequired.text().to_string(),
            Reason::NotAllowed => Msg::ProblemNotAllowed.text().to_string(),
        }
    }
}

/// 型の名前(列の型の窓と同じ文言)。
pub fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Text => Msg::TypeText.text(),
        Kind::Number => Msg::TypeNumber.text(),
        Kind::Checkbox => Msg::TypeCheckbox.text(),
        Kind::Date => Msg::TypeDate.text(),
        Kind::DateTime => Msg::TypeDateTime.text(),
        Kind::List => Msg::TypeList.text(),
        Kind::Recurrence => Msg::TypeRecurrence.text(),
    }
}

/// 決まりを書けない列(計算の列)。
pub fn computed(col: &str) -> bool {
    col.starts_with("file.") || col.starts_with("formula.")
}

/// 選べる値と比べる値の文字。リストの要素と入れ子は Other として扱わない。
fn scalar_text(v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.clone()),
        Value::Int(i) => Some(i.to_string()),
        Value::Float(f) => Some(format!("{f:?}")),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null | Value::List(_) | Value::Other => None,
    }
}

/// 値 `v`(None はキーが無い)の問題。型 → 必須 → 選べる値の順で、最初の1つ。
pub fn problem(kind: Kind, rule: Option<&Rule>, v: Option<&Value>) -> Option<Reason> {
    if let Some(v) = v {
        if !types::fits(kind, v) {
            return Some(match (kind, scalar_text(v)) {
                (Kind::Recurrence, Some(t)) => Reason::Rule(t),
                _ => Reason::Type(kind),
            });
        }
    }
    let rule = rule?;
    let empty = v.is_none_or(types::is_empty);
    if empty {
        return rule.required.then_some(Reason::Required);
    }
    let allowed = rule.values.as_ref()?;
    let ok = |x: &Value| scalar_text(x).is_some_and(|t| allowed.contains(&t));
    let fine = match v {
        Some(Value::List(items)) => items.iter().filter(|x| !types::is_empty(x)).all(ok),
        Some(x) => ok(x),
        None => true,
    };
    (!fine).then_some(Reason::NotAllowed)
}

/// `--check` の1つの問題(CLI-23)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub row: RowId,
    pub col: String,
    /// キーの行(1始まり)。キーが無い・行の分からない読み込み口は None。
    pub line: Option<usize>,
    pub reason: Reason,
}

/// 行 `rows` の各ノートの全部のキーと、決まりのある列を確かめる(CLI-23)。`kind` は列の型(CE-2 の順)。
/// 結果は行の順、同じ行では行の番号の順(キーの無い問題は後ろ)。
pub fn check(
    src: &dyn Source,
    rows: &[RowId],
    kind: &dyn Fn(&str) -> Kind,
    rules: &BTreeMap<String, Rule>,
) -> Vec<Found> {
    let mut cols: Vec<String> = src.columns().into_iter().filter(|c| !computed(c)).collect();
    for c in rules.keys() {
        if !computed(c) && !cols.contains(c) {
            cols.push(c.clone());
        }
    }
    let kinds: Vec<Kind> = cols.iter().map(|c| kind(c)).collect();
    let mut out = Vec::new();
    for row in rows {
        let lines = if src.notes() {
            key_line_numbers(src, row)
        } else {
            BTreeMap::new()
        };
        let mut found: Vec<Found> = Vec::new();
        for (c, k) in cols.iter().zip(&kinds) {
            let v = src.get(row, c).value;
            if let Some(reason) = problem(*k, rules.get(c), v.as_ref()) {
                found.push(Found {
                    row: row.clone(),
                    col: c.clone(),
                    line: v.as_ref().and(lines.get(c).copied()),
                    reason,
                });
            }
        }
        found.sort_by_key(|f| f.line.unwrap_or(usize::MAX));
        out.extend(found);
    }
    out
}

/// ノートのファイルのキーの行の番号(1始まり)。読めなければ空。
fn key_line_numbers(src: &dyn Source, row: &RowId) -> BTreeMap<String, usize> {
    let (path, _) = src.locate(row);
    let Ok(bytes) = crate::textfile::read_bytes(path) else {
        return BTreeMap::new();
    };
    let Some(keys) = crate::frontmatter::key_lines(&bytes) else {
        return BTreeMap::new();
    };
    keys.into_iter()
        .map(|k| {
            // 行の数は1か所で短い区切りの中だけ数えるので、外の部品(bytecount)は使わない。
            #[allow(clippy::naive_bytecount)]
            let line = bytes[..k.token.start]
                .iter()
                .filter(|b| **b == b'\n')
                .count()
                + 1;
            (k.key, line)
        })
        .collect()
}
