//! 決まりを書き直す(routine.rule-rewrite)。型が `recurrence` の列の、選んだ行(選んでいなければ今の行)の
//! 読める決まりを、同じ回の日になる画面の言語の形(`every 3m 15` → `3ヶ月ごと 15日`)に書き直して、ためる変更にする
//! (1手。保存の確かめで差分を見て、`u` で取り消せる)。読めない決まり・空のセルは変えない。

use super::app::App;
use super::input::bulk_tail;
use mdgrid::i18n::{Lang, Msg};
use mdgrid::recurrence::Rule;
use mdgrid::source::{NewValue, RowId};
use mdgrid::types::Kind;

impl App {
    /// パレットか操作の一覧の「決まりを書き直す」。
    pub(crate) fn rule_rewrite(&mut self) {
        if self.readonly {
            self.message = Some(super::startup::READONLY.into());
            return;
        }
        let Some(col) = self.cols.get(self.col).cloned() else {
            return;
        };
        if self.col_type(&col) != Kind::Recurrence {
            self.message = Some(Msg::RuleRewriteOnly.text().into());
            return;
        }
        let ja = mdgrid::i18n::current() == Lang::Ja;
        let mut reasons: Vec<String> = Vec::new();
        let mut items: Vec<(RowId, Option<NewValue>)> = Vec::new();
        for r in self.regex_rows() {
            let Ok(text) = self.editable(&r, &col) else {
                continue;
            };
            let Some(rule) = Rule::parse(&text) else {
                continue;
            };
            let out = rule.text(ja);
            if out != text.trim() {
                items.push((r, Some(NewValue::Str(out))));
            }
        }
        let skips = self.changes.set_each(self.src.as_ref(), &col, &items);
        reasons.extend(skips.iter().map(|s| s.reason.clone()));
        let done = items.len() - skips.len();
        self.stay.extend(items.into_iter().map(|(r, _)| r));
        self.regrid = true;
        let mut msg = Msg::RuleRewritten.fill(&[&self.title(&col), &done]);
        bulk_tail(&mut msg, 0, reasons);
        self.message = Some(msg);
    }
}
