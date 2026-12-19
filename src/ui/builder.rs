//! 繰り返しの決まりの組み立ての窓(routine.rule-builder。cell-edit.type-editor の `recurrence` の型の窓)。
//!
//! 型が `recurrence` の列のセルと新しいノートの窓の欄を直すとき、入力ボックスの下(入らなければ上。新しいノートの
//! 窓では欄の横)に重ねる。入力ボックスはそのまま打てて、打った決まりが読めれば窓の選びもそれに合わせる。窓で
//! 選ぶと、入力ボックスの文字が画面の言語の1行の形(`3ヶ月ごと 15日`・`every 3m 15`)になる。登録は Enter
//! (入力ボックスの文字を確定する。ほかの直しと同じためる変更)。
//!
//! キー(tbd~routine.rule-builder-keys の仮決め): 入力ボックスから ↓ で窓に入り、↑↓ で項目を移り、一番上の項目で
//! ↑ を押すと入力ボックスに戻る。←→ は1つを選ぶ項目(単位・間隔・決め方・何回目・曜日の1つ)では値を変え、
//! いくつも選べる項目(週の曜日・日・月)では印を動かし、Space で選ぶ・外す。窓の中で Space 以外の字を打つと、
//! 入力ボックスに戻ってその字を入れる。窓の一番下の縁にキーの案内を出す。
//! 印(SR-15): 選んだ値は `[ ]` で囲み、窓で今いる項目は頭に `>`、いる値は反転。

use super::app::App;
use super::input::input_box;
use super::keymap::{Action, Mode};
use super::list::splice;
use super::popup::{self, Frame};
use super::view::visible_layout;
use super::width::width;
use mdgrid::i18n::{Lang, Msg};
use mdgrid::recurrence::{DaySpec, Rule};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

/// 窓の幅。
const W: usize = 52;
/// 日の項目の1行の数。
const DAYS_PER_LINE: usize = 8;
/// 間隔の上限。
const MAX_N: u32 = 99;

/// 単位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Day,
    Week,
    Month,
    Year,
}

const UNITS: [Unit; 4] = [Unit::Day, Unit::Week, Unit::Month, Unit::Year];

/// 何回目の曜日の、曜日の選び(0 = 日 … 6 = 土、7 = 平日)。
const WEEKDAY_ANY: u32 = 7;

/// 項目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Unit,
    Interval,
    /// 日の決め方(日付で・曜日で)。
    How,
    /// 週の曜日(いくつも)。
    Weekdays,
    /// 何回目(第1〜第5・最終)。
    Nth,
    /// 何回目のその曜日(1つ。平日も)。
    Weekday,
    /// 日(1〜31・末日。いくつも)。
    Days,
    /// 月(1〜12。いくつも)。
    Months,
}

/// 組み立ての窓の状態(入力ボックスが持つ)。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Builder {
    /// 窓で今いる項目(並びの番号)。None なら入力ボックスにいる。
    pub focus: Option<usize>,
    /// いくつも選べる項目の印の位置。
    cursor: usize,
    unit: Unit,
    n: u32,
    /// 日の決め方が曜日か(月・年で、間隔が1のとき)。
    by_weekday: bool,
    /// 週の曜日(0 = 日 … 6 = 土。小さい順)。
    weekdays: Vec<u32>,
    /// 何回目(1〜5、-1 は最終)。
    nth: i32,
    /// 何回目の曜日の曜日(0〜6、7 は平日)。
    weekday: u32,
    /// 日(1〜31。小さい順)と末日。
    days: Vec<u32>,
    last: bool,
    /// 月(1〜12。小さい順)。
    months: Vec<u32>,
    /// 最後に窓へ読んだ入力の文字(打つたびに読み直す)。
    seen: String,
}

impl Builder {
    /// 入力の最初の文字 `text` から窓を作る。読める決まりなら、その決まりを選んだ状態で開く。
    pub(crate) fn open(text: &str) -> Builder {
        let mut b = Builder {
            seen: text.to_string(),
            ..Builder::blank(Unit::Week)
        };
        if let Some(r) = Rule::parse(text) {
            b.take(&r);
        }
        b
    }

    /// 何も選んでいない窓(単位 `unit`、間隔 1)。
    fn blank(unit: Unit) -> Builder {
        Builder {
            focus: None,
            cursor: 0,
            unit,
            n: 1,
            by_weekday: false,
            weekdays: Vec::new(),
            nth: 1,
            weekday: 1,
            days: Vec::new(),
            last: false,
            months: Vec::new(),
            seen: String::new(),
        }
    }

    /// 決まり `r` を選んだ状態にする(窓で表せない形は変えない)。
    fn take(&mut self, r: &Rule) {
        let mut b = Builder {
            focus: self.focus,
            cursor: self.cursor,
            seen: self.seen.clone(),
            ..Builder::blank(Unit::Day)
        };
        let n = |x: &i64| u32::try_from(*x).unwrap_or(1).clamp(1, MAX_N);
        let nth_spec = |b: &mut Builder, spec: &DaySpec| match spec {
            DaySpec::Days { days, last } => {
                b.days.clone_from(days);
                b.last = *last;
            }
            DaySpec::Nth { nth, weekday } => {
                b.by_weekday = true;
                b.nth = *nth;
                b.weekday = *weekday;
            }
            DaySpec::NthWeekday(nth) => {
                b.by_weekday = true;
                b.nth = *nth;
                b.weekday = WEEKDAY_ANY;
            }
        };
        match r {
            Rule::Daily => b.unit = Unit::Day,
            Rule::Every(k) => {
                b.unit = Unit::Day;
                b.n = n(k);
            }
            Rule::Weekly(days) => {
                b.unit = Unit::Week;
                b.weekdays.clone_from(days);
            }
            Rule::EveryWeeks { n: k, days } => {
                b.unit = Unit::Week;
                b.n = n(k);
                b.weekdays.clone_from(days);
            }
            Rule::Monthly { days, last } => {
                b.unit = Unit::Month;
                b.days.clone_from(days);
                b.last = *last;
            }
            Rule::EveryMonths { n: k, days, last } => {
                b.unit = Unit::Month;
                b.n = n(k);
                b.days.clone_from(days);
                b.last = *last;
            }
            Rule::EveryYears(k) => {
                b.unit = Unit::Year;
                b.n = n(k);
            }
            Rule::Calendar { months, spec } => {
                b.unit = if months.is_empty() {
                    Unit::Month
                } else {
                    Unit::Year
                };
                b.months.clone_from(months);
                // 毎年の、日を書かない形は1日(routine.rule-yearly)。窓では日を選ばない形で見せる。
                if months.is_empty()
                    || *spec
                        != (DaySpec::Days {
                            days: vec![1],
                            last: false,
                        })
                {
                    nth_spec(&mut b, spec);
                }
            }
        }
        *self = b;
    }

    /// 今の単位と間隔で見せる項目の並び。
    fn fields(&self) -> Vec<Field> {
        let mut v = vec![Field::Unit, Field::Interval];
        match self.unit {
            Unit::Day => {}
            Unit::Week => v.push(Field::Weekdays),
            Unit::Month | Unit::Year => {
                // N 年ごとは起点と同じ月日だけ(routine.rule-every-years)。
                if self.unit == Unit::Year && self.n > 1 {
                    return v;
                }
                if self.unit == Unit::Year {
                    v.push(Field::Months);
                }
                // 曜日で決めるのは間隔が1のときだけ(N か月ごとは日付で。routine.rule-every-months)。
                if self.n == 1 {
                    v.push(Field::How);
                }
                if self.by_weekday && self.n == 1 {
                    v.push(Field::Nth);
                    v.push(Field::Weekday);
                } else {
                    v.push(Field::Days);
                }
            }
        }
        v
    }

    fn field(&self) -> Option<Field> {
        let f = self.fields();
        self.focus.and_then(|k| f.get(k).copied())
    }

    /// 窓の選びの決まり。
    fn rule(&self) -> Rule {
        let n = i64::from(self.n);
        let nth = || {
            if self.weekday == WEEKDAY_ANY {
                DaySpec::NthWeekday(self.nth)
            } else {
                DaySpec::Nth {
                    nth: self.nth,
                    weekday: self.weekday,
                }
            }
        };
        match self.unit {
            Unit::Day if n == 1 => Rule::Daily,
            Unit::Day => Rule::Every(n),
            Unit::Week if n == 1 => Rule::Weekly(self.weekdays.clone()),
            Unit::Week => Rule::EveryWeeks {
                n,
                days: self.weekdays.clone(),
            },
            Unit::Month if n == 1 && self.by_weekday => Rule::Calendar {
                months: Vec::new(),
                spec: nth(),
            },
            Unit::Month if n == 1 => Rule::Monthly {
                days: self.days.clone(),
                last: self.last,
            },
            Unit::Month => Rule::EveryMonths {
                n,
                days: self.days.clone(),
                last: self.last,
            },
            Unit::Year if n > 1 => Rule::EveryYears(n),
            Unit::Year => Rule::Calendar {
                months: self.months.clone(),
                spec: if self.by_weekday {
                    nth()
                } else if self.days.is_empty() && !self.last {
                    DaySpec::Days {
                        days: vec![1],
                        last: false,
                    }
                } else {
                    DaySpec::Days {
                        days: self.days.clone(),
                        last: self.last,
                    }
                },
            },
        }
    }

    /// 画面の言語の1行の形(日本語の画面なら日本語の形、ほかは英語の形)。
    pub(crate) fn text(&self, lang: Lang) -> String {
        self.rule().text(lang == Lang::Ja)
    }

    /// いくつも選べる項目の値の数(日は 1〜31 と末日)。
    fn options(field: Field) -> usize {
        match field {
            Field::Weekdays => 7,
            Field::Days => 32,
            Field::Months => 12,
            _ => 0,
        }
    }

    /// ←→ で値を変えるか印を動かす(`step` は -1 か 1)。
    fn step(&mut self, step: i32) {
        let Some(f) = self.field() else {
            return;
        };
        let cycle = |v: usize, len: usize| -> usize {
            (v as i64 + i64::from(step)).rem_euclid(len as i64) as usize
        };
        match f {
            Field::Unit => {
                let i = UNITS.iter().position(|u| *u == self.unit).unwrap_or(0);
                self.unit = UNITS[cycle(i, UNITS.len())];
            }
            Field::Interval => {
                self.n = (i64::from(self.n) + i64::from(step)).clamp(1, i64::from(MAX_N)) as u32;
            }
            Field::How => self.by_weekday = !self.by_weekday,
            Field::Nth => {
                let all = [1, 2, 3, 4, 5, -1];
                let i = all.iter().position(|k| *k == self.nth).unwrap_or(0);
                self.nth = all[cycle(i, all.len())];
            }
            Field::Weekday => {
                // 月曜から並べ(月…日・平日)、日曜は 0。
                let order = [1, 2, 3, 4, 5, 6, 0, WEEKDAY_ANY];
                let i = order.iter().position(|d| *d == self.weekday).unwrap_or(0);
                self.weekday = order[cycle(i, order.len())];
            }
            Field::Weekdays | Field::Days | Field::Months => {
                self.cursor = cycle(self.cursor, Self::options(f));
            }
        }
    }

    /// Space: 印の値を選ぶ・外す。
    fn toggle(&mut self) {
        let Some(f) = self.field() else {
            return;
        };
        let flip = |v: &mut Vec<u32>, x: u32| {
            if let Some(i) = v.iter().position(|y| *y == x) {
                v.remove(i);
            } else {
                v.push(x);
                v.sort_unstable();
            }
        };
        match f {
            // 印は月曜から(0 番目が月曜、6 番目が日曜)。
            Field::Weekdays => flip(&mut self.weekdays, (self.cursor as u32 + 1) % 7),
            Field::Days if self.cursor == 31 => self.last = !self.last,
            Field::Days => flip(&mut self.days, self.cursor as u32 + 1),
            Field::Months => flip(&mut self.months, self.cursor as u32 + 1),
            _ => {}
        }
    }

    /// 項目を移る(`down` なら下へ)。一番上で上へ行くと入力ボックスへ。
    fn move_focus(&mut self, down: bool) {
        let n = self.fields().len();
        self.focus = match (self.focus, down) {
            (None, true) => Some(0),
            (None, false) => None,
            (Some(0), false) => None,
            (Some(k), false) => Some(k - 1),
            (Some(k), true) => Some((k + 1).min(n - 1)),
        };
        self.cursor = 0;
    }
}

/// 窓の位置。
struct Geom {
    x: usize,
    top: usize,
}

/// 窓の位置: 入力ボックスの下、入らなければ上(新しいノートの窓では欄の横)。入らない・幅が足りないなら None。
fn geometry(app: &App, w: usize, limit: usize) -> Option<Geom> {
    if app.mode != Mode::Edit || app.detail.is_some() {
        return None;
    }
    let b = app.input.as_ref()?.rb.as_ref()?;
    if w < W {
        return None;
    }
    let h = rows(app, b).len();
    if app.note.flow.is_some() {
        let (form, vx, ay) = super::new_note::form_anchor(app, w)?;
        let want = popup::Want {
            n: h,
            frame: 0,
            min_vis: h,
            iw: W,
            min_w: W,
        };
        let s = popup::beside(form, ay, vx, want, w, limit)?;
        return Some(Geom { x: s.x, top: s.top });
    }
    let (lay, cols) = visible_layout(app);
    let ib = input_box(app, &lay, &cols)?;
    let top = if limit.saturating_sub(ib.y + 1) >= h {
        ib.y + 1
    } else if ib.y >= h {
        ib.y - h
    } else {
        return None;
    };
    Some(Geom {
        x: ib.x.min(w - W),
        top,
    })
}

/// 窓が画面に出ているか。
pub(crate) fn shown(app: &App) -> bool {
    let w = app.size.0.saturating_sub(1) as usize;
    let h = app.size.1.saturating_sub(1) as usize;
    geometry(app, w, h.saturating_sub(2)).is_some()
}

/// 縁の行(端の文字 `l`・`r` の間に横の線と文字)。
fn edge(f: Frame, text: &str, l: char, r: char) -> String {
    let inner = W - 2;
    let tw = width(text);
    if tw > inner {
        return format!("{l}{}{r}", f.line(inner));
    }
    let left = 1.min(inner - tw);
    format!("{l}{}{text}{}{r}", f.line(left), f.line(inner - tw - left))
}

/// 項目の名前。
fn field_label(f: Field) -> &'static str {
    match f {
        Field::Unit => Msg::RuleBuildUnit.text(),
        Field::Interval => Msg::RuleBuildInterval.text(),
        Field::How => Msg::RuleBuildHow.text(),
        Field::Weekdays | Field::Weekday => Msg::RuleBuildWeekday.text(),
        Field::Nth => Msg::RuleBuildNth.text(),
        Field::Days => Msg::RuleBuildDay.text(),
        Field::Months => Msg::RuleBuildMonth.text(),
    }
}

/// 項目の値の並び: (見せる字, 選んでいるか)。
fn values(b: &Builder, f: Field) -> Vec<(String, bool)> {
    // 1970-01-04 は日曜(日数 3)。
    let wd = |d: u32| mdgrid::types::weekday_short(3 + i64::from(d)).to_string();
    match f {
        Field::Unit => UNITS
            .iter()
            .map(|u| {
                let t = match u {
                    Unit::Day => Msg::RuleBuildDays.text(),
                    Unit::Week => Msg::RuleBuildWeeks.text(),
                    Unit::Month => Msg::RuleBuildMonths.text(),
                    Unit::Year => Msg::RuleBuildYears.text(),
                };
                (t.to_string(), *u == b.unit)
            })
            .collect(),
        Field::Interval => vec![(b.n.to_string(), true)],
        Field::How => vec![
            (Msg::RuleBuildByDate.text().to_string(), !b.by_weekday),
            (Msg::RuleBuildByWeekday.text().to_string(), b.by_weekday),
        ],
        Field::Weekdays => [1, 2, 3, 4, 5, 6, 0]
            .iter()
            .map(|d| (wd(*d), b.weekdays.contains(d)))
            .collect(),
        Field::Nth => [1, 2, 3, 4, 5, -1]
            .iter()
            .map(|k| {
                let t = if *k == -1 {
                    Msg::RuleBuildLast.text().to_string()
                } else {
                    k.to_string()
                };
                (t, *k == b.nth)
            })
            .collect(),
        Field::Weekday => [1, 2, 3, 4, 5, 6, 0, WEEKDAY_ANY]
            .iter()
            .map(|d| {
                let t = if *d == WEEKDAY_ANY {
                    Msg::RuleBuildAnyWeekday.text().to_string()
                } else {
                    wd(*d)
                };
                (t, *d == b.weekday)
            })
            .collect(),
        Field::Days => (1..=31)
            .map(|d| (d.to_string(), b.days.contains(&d)))
            .chain([(Msg::RuleBuildLastDay.text().to_string(), b.last)])
            .collect(),
        Field::Months => (1..=12)
            .map(|m| (m.to_string(), b.months.contains(&m)))
            .collect(),
    }
}

/// 窓の行(各行は幅 W の span の並び)。
fn rows(app: &App, b: &Builder) -> Vec<Vec<Span<'static>>> {
    let f = popup::frame(app);
    let mut out: Vec<Vec<Span<'static>>> = vec![vec![Span::raw(edge(
        f,
        &format!(" {} ", Msg::RuleBuildTitle.text()),
        f.tl,
        f.tr,
    ))]];
    let label_w: usize = 8;
    let multi = |fd: Field| matches!(fd, Field::Weekdays | Field::Days | Field::Months);
    for (k, fd) in b.fields().into_iter().enumerate() {
        let here = b.focus == Some(k);
        let vals = values(b, fd);
        let per = if fd == Field::Days {
            DAYS_PER_LINE
        } else {
            vals.len()
        };
        for (line, chunk) in vals.chunks(per.max(1)).enumerate() {
            let mut spans = vec![Span::raw(f.v.to_string())];
            let head = if line == 0 {
                let mark = if here { ">" } else { " " };
                format!("{mark}{}", field_label(fd))
            } else {
                " ".into()
            };
            let pad = label_w.saturating_sub(width(&head));
            spans.push(Span::raw(format!("{head}{}", " ".repeat(pad))));
            let mut used = label_w;
            for (j, (t, on)) in chunk.iter().enumerate() {
                let idx = line * per + j;
                // 数は2桁にそろえる(日と月の並びの縦をそろえる)。
                let t = if t.chars().all(|c| c.is_ascii_digit()) && t.len() < 2 && multi(fd) {
                    format!(" {t}")
                } else {
                    t.clone()
                };
                let cell = if *on {
                    format!("[{t}]")
                } else {
                    format!(" {t} ")
                };
                let at = here && (if multi(fd) { idx == b.cursor } else { *on });
                let st = if at {
                    Style::default().add_modifier(Modifier::REVERSED)
                } else {
                    Style::default()
                };
                used += width(&cell);
                spans.push(Span::styled(cell, st));
            }
            let inner = W - 2;
            spans.push(Span::raw(" ".repeat(inner.saturating_sub(used))));
            spans.push(Span::raw(f.v.to_string()));
            out.push(spans);
        }
    }
    out.push(vec![Span::raw(edge(
        f,
        &format!(" {} ", Msg::RuleBuildKeys.text()),
        f.bl,
        f.br,
    ))]);
    out
}

/// 下の帯より上の行(`lines`)に窓を重ねる。
pub(crate) fn overlay(app: &App, lines: &mut [Line<'static>], w: usize) {
    let Some(g) = geometry(app, w, lines.len()) else {
        return;
    };
    let Some(b) = app.input.as_ref().and_then(|i| i.rb.as_ref()) else {
        return;
    };
    for (k, row) in rows(app, b).into_iter().enumerate() {
        let Some(line) = lines.get_mut(g.top + k) else {
            continue;
        };
        let mut x = g.x;
        for span in row {
            let sw = width(&span.content);
            *line = splice(line, x, span, sw, w);
            x += sw;
        }
    }
}

impl App {
    /// 組み立ての窓の操作。扱ったら true(入力ボックスの動作に渡さない)。窓が出ていなければ扱わない。
    pub(crate) fn builder_action(&mut self, action: Action) -> bool {
        if !shown(self) {
            return false;
        }
        let Some(b) = self.input.as_mut().and_then(|i| i.rb.as_mut()) else {
            return false;
        };
        let focused = b.focus.is_some();
        match action {
            Action::ListDown => b.move_focus(true),
            Action::ListUp if focused => b.move_focus(false),
            Action::CursorLeft if focused => b.step(-1),
            Action::CursorRight if focused => b.step(1),
            _ => return false,
        }
        if focused && matches!(action, Action::CursorLeft | Action::CursorRight) {
            self.builder_write();
        }
        true
    }

    /// 窓の中で打った字: Space は印の値を選ぶ・外す。ほかの字は入力ボックスに戻して入れる(false を返す)。
    pub(crate) fn builder_insert(&mut self, c: char) -> bool {
        if !shown(self) {
            return false;
        }
        let Some(b) = self.input.as_mut().and_then(|i| i.rb.as_mut()) else {
            return false;
        };
        if b.focus.is_none() {
            return false;
        }
        if c == ' ' {
            b.toggle();
            self.builder_write();
            return true;
        }
        b.focus = None;
        false
    }

    /// 窓の選びを、入力ボックスの文字(画面の言語の形)にする。
    fn builder_write(&mut self) {
        let lang = mdgrid::i18n::current();
        let Some(i) = &mut self.input else {
            return;
        };
        let Some(b) = &mut i.rb else {
            return;
        };
        i.text = b.text(lang);
        i.cursor = i.text.len();
        i.touched = true;
        i.fresh = false;
        b.seen.clone_from(&i.text);
    }

    /// 入力ボックスの文字が変わったら、読める決まりなら窓の選びをそれに合わせる。
    pub(crate) fn builder_follow(&mut self) {
        let Some(i) = &mut self.input else {
            return;
        };
        let Some(b) = &mut i.rb else {
            return;
        };
        if b.seen == i.text {
            return;
        }
        b.seen.clone_from(&i.text);
        if let Some(r) = Rule::parse(&i.text) {
            b.take(&r);
        }
    }
}
