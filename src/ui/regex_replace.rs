//! 正規表現で置き換える(cell-edit.regex-replace・cell-edit.regex-replace-each・cell-edit.regex-replace-skip)。
//! 表の今の列の、選んだ行(選んでいなければ今の行)の値を、パレットの続きの入力で打った正規表現と置き換える文字で
//! 置き換え、ためる変更として1手にまとめる。リストの値は要素ごとに置き換え、空になった要素を外す。

use super::app::App;
use super::input::{bulk_tail, parse, read_only_lead, Entry};
use super::native_io::Ask;
use mdgrid::i18n::Msg;
use mdgrid::source::{NewValue, RowId};
use mdgrid::types::Kind;
use regex::Regex;

/// 正規表現の大きさの上限(組み立てた形のバイト数)。打ち間違いで大きな形を組んで固まらないように。
const SIZE_LIMIT: usize = 1 << 20;

/// 正規表現を読む。読めなければ理由(regex の誤りの最後の行)。
pub(crate) fn compile(pattern: &str) -> Result<Regex, String> {
    regex::RegexBuilder::new(pattern)
        .size_limit(SIZE_LIMIT)
        .build()
        .map_err(|e| {
            let text = e.to_string();
            let last = text
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or_default();
            last.trim().trim_start_matches("error: ").to_string()
        })
}

/// リストの要素ごとに置き換え、空になった要素を外す。変わらなければ None。
pub(crate) fn replace_items(re: &Regex, to: &str, items: &[String]) -> Option<Vec<String>> {
    let out: Vec<String> = items
        .iter()
        .map(|i| re.replace_all(i, to).into_owned())
        .filter(|i| !i.is_empty())
        .collect();
    (out != items).then_some(out)
}

impl App {
    /// パレット・操作の一覧の「正規表現で置き換える」: 今の列で、続けて正規表現を打つ。
    pub(crate) fn start_regex_replace(&mut self) {
        if self.readonly {
            self.message = Some(super::startup::READONLY.into());
            return;
        }
        let Some(col) = self.cols.get(self.col).cloned() else {
            return;
        };
        if col.starts_with("file.") || col.starts_with("formula.") {
            self.message = Some(Msg::RegexComputed.into());
            return;
        }
        if self.regex_rows().is_empty() {
            self.message = Some(Msg::NoRowToSelect.into());
            return;
        }
        self.open_ask(Ask::RegexFind(col));
    }

    /// 置き換える行: 選んだ行(畳んだまとまりの中の行を除く)、選んでいなければ今の行。
    pub(crate) fn regex_rows(&self) -> Vec<RowId> {
        let sel = self.selection();
        if sel.is_empty() {
            return self.cur_row().into_iter().collect();
        }
        let hidden: std::collections::HashSet<&RowId> = self
            .groups
            .iter()
            .filter(|(h, _)| self.folded.contains(h))
            .flat_map(|(_, r)| self.rows[r.clone()].iter())
            .collect();
        sel.into_iter().filter(|r| !hidden.contains(r)).collect()
    }

    /// 正規表現を決めた: 読めなければ理由を出して入力を開いたまま、読めれば続けて置き換える文字を打つ。
    pub(crate) fn regex_find_done(&mut self, col: String, pattern: &str) {
        if pattern.is_empty() {
            self.message = Some(Msg::RegexEmpty.into());
            return;
        }
        if let Err(e) = compile(pattern) {
            self.message = Some(Msg::RegexBad.fill(&[&e]));
            return;
        }
        self.open_ask(Ask::RegexTo {
            col,
            pattern: pattern.to_string(),
        });
    }

    /// 置き換える文字を決めた: 行ごとに置き換えて、ためる変更にする(1手)。
    pub(crate) fn regex_replace_run(&mut self, col: &str, pattern: &str, to: &str) {
        self.close_palette();
        let Ok(re) = compile(pattern) else {
            return;
        };
        let kind = self.col_type(col);
        let entry = match kind {
            Kind::Number => Entry::Number,
            Kind::Checkbox => Entry::Checkbox,
            Kind::Date => Entry::Date,
            Kind::DateTime => Entry::DateTime,
            Kind::Text | Kind::List | Kind::Recurrence => Entry::Text,
        };
        let mut reasons: Vec<String> = Vec::new();
        let mut items: Vec<(RowId, Option<NewValue>)> = Vec::new();
        for r in self.regex_rows() {
            if self.is_list_cell(&r, col) {
                match self.list_of(&r, col) {
                    Ok(list) => {
                        if let Some(out) = replace_items(&re, to, &list) {
                            let v = if out.is_empty() {
                                NewValue::Null
                            } else {
                                NewValue::List(out)
                            };
                            items.push((r, Some(v)));
                        }
                    }
                    Err(e) => reasons.push(e.trim_start_matches(read_only_lead()).to_string()),
                }
                continue;
            }
            let text = match self.editable(&r, col) {
                Ok(t) => t,
                Err(e) => {
                    reasons.push(e.trim_start_matches(read_only_lead()).to_string());
                    continue;
                }
            };
            let out = re.replace_all(&text, to);
            if out == text {
                continue;
            }
            match parse(entry, &out, self.today, self.date_input()) {
                Ok(v) => items.push((r, Some(v))),
                Err(e) => reasons.push(e),
            }
        }
        let skips = self.changes.set_each(self.src.as_ref(), col, &items);
        reasons.extend(skips.iter().map(|s| s.reason.clone()));
        let done = items.len() - skips.len();
        self.stay.extend(items.into_iter().map(|(r, _)| r));
        self.regrid = true;
        let mut msg = if done == 0 && reasons.is_empty() {
            Msg::RegexNoHit.fill(&[&pattern])
        } else {
            Msg::RegexReplaced.fill(&[&self.title(col), &done])
        };
        bulk_tail(&mut msg, 0, reasons);
        self.message = Some(msg);
    }
}
