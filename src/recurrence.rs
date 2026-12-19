//! ルーチンの決まり(routine.rule の仲間)の語の表と読み方。ここは決まりの文を読んで、今日までの一番新しい回の日と
//! 今日以後の一番近い回の日を決めるだけで、文言は持たない(打ち込みを読む語なので、画面の言語によらず英語と日本語の
//! 形をどちらも読む。日付の言葉の datewords と同じ)。どの形も RRULE(RFC 5545)の組に写せる。
//!
//! 読む形(英語は大文字と小文字を区別しない。全角の英数字と空白は半角として読み、`,`・`、`・`・` は空白と同じ):
//! - 毎日: `daily`・`毎日`
//! - 毎週: `weekly mon thu`・`毎週 月 木`(曜日は `mon`〜`sun`・`monday`〜`sunday`・`月`〜`日`・`月曜`・`月曜日`)
//! - 平日: `weekdays`・`平日`(`weekly mon tue wed thu fri` と同じ)
//! - 毎月: `monthly 1 15`・`monthly last`・`毎月 1日 15日`・`毎月 末日`(31 日の無い月には 31 日の回が無い)
//! - 何回目の曜日: `monthly 2nd tue`・`monthly last fri`・`毎月 第2火曜`・`毎月 最終金曜`(その回目の無い月は無し)
//! - 月の何回目の平日: `monthly 1st weekday`・`monthly last weekday`・`毎月 第1平日`・`毎月 最終平日`
//! - 決まった月: `yearly jun sep dec 15`・`yearly mar last fri`・`毎年 6月 9月 12月 15日`・`毎年 3月 最終金曜`
//!   (日も曜日も書かなければ1日。その日の無い年は無し)
//! - N 日ごと: `every 3d`・`3日ごと`(起点の列 `start` の日から)
//! - N 週ごと: `every 2w fri`・`2週ごと 金`(起点の日のある週(月曜から)から。曜日を書かなければ起点の曜日)
//! - N か月ごと: `every 3m`・`every 3m 15`・`3ヶ月ごと`・`3ヶ月ごと 15日`(起点の月から。日を書かなければ起点の日。
//!   その日の無い月は無し)。`隔月` は `every 2m`、`quarterly`・`四半期ごと` は `every 3m`
//! - N 年ごと: `every 2y`・`2年ごと`(起点の年から、起点と同じ月日。その日の無い年は無し)
//!
//! 日は時刻とタイムゾーンを持たない暦の日付(1970-01-01 からの日数)で数える(routine.rule-calendar-days)。

use crate::i18n::Msg;

/// routine.rule-type-describe: AI に渡す、繰り返しの決まりの書き方の一覧(MCP の `describe` に添える)。読むのは AI なので
/// 英語の文で、書き方は英語の形と日本語の形の両方。扱わない繰り返しも並べる。
pub const GUIDE: &str = "Write a repeat rule on one line, in English or in Japanese (both read the same; the value is kept as written): daily / 毎日; weekly mon thu / 毎週 月 木; weekdays / 平日; monthly 1 15 / 毎月 1日 15日; monthly last / 毎月 末日; monthly 2nd tue / 毎月 第2火曜; monthly last fri / 毎月 最終金曜; monthly last weekday / 毎月 最終平日; yearly jun sep dec 15 / 毎年 6月 9月 12月 15日; yearly mar last fri / 毎年 3月 最終金曜; every 3d / 3日ごと; every 2w fri / 2週ごと 金; every 3m / 3ヶ月ごと; every 3m 15 / 3ヶ月ごと 15日; every 2m / 隔月; quarterly / 四半期ごと; every 2y / 2年ごと. The every forms count from the date in the start column, and a date in the end column stops the runs after it. Not handled: moving a run to the business day before or after a weekend or holiday, the Nth business day, counting from the day a task was finished, ending after N runs (use end), two rules in one value (use two routines), and times of day.";
use crate::types;

/// routine.rule-type-writes: 書いた決まり `text` の、今日以後の3回の日の1行(`<列> の次の回: …`)。読めない・
/// 起点の要る決まり(起点は書いた値から分からない)なら None。日は `2026-12-08(火)` の形。
pub fn next_runs_line(col: &str, text: &str, today: i64) -> Option<String> {
    let rule = Rule::parse(text)?;
    let days: Vec<String> = rule
        .upcoming(None, today, 3)
        .into_iter()
        .map(|d| Msg::DateWordsDay.fill(&[&types::format_date(d), &types::weekday_short(d)]))
        .collect();
    let [a, b, c] = &days[..] else {
        return None;
    };
    Some(Msg::RuleWriteNext.fill(&[&col, a, b, c]))
}

/// 決まり。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    /// 毎日。
    Daily,
    /// 毎週。曜日(0 = 日 … 6 = 土)の並び(小さい順、重なりなし)。
    Weekly(Vec<u32>),
    /// 毎月。日(1〜31)の並び(小さい順、重なりなし)と、月の末日か。
    Monthly { days: Vec<u32>, last: bool },
    /// 起点の日から N 日ごと(N は 1 以上)。
    Every(i64),
    /// 起点の週から N 週ごとの、曜日の並び(空なら起点の曜日)。
    EveryWeeks { n: i64, days: Vec<u32> },
    /// 起点の月から N か月ごとの、日の並びと末日(どちらも無ければ起点の日)。
    EveryMonths { n: i64, days: Vec<u32>, last: bool },
    /// 起点の年から N 年ごとの、起点と同じ月日。
    EveryYears(i64),
    /// 月(1〜12。空なら毎月)の、決めた日。
    Calendar { months: Vec<u32>, spec: DaySpec },
}

/// 月の中のどの日か(Rule::Calendar)。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DaySpec {
    /// 日の並びと末日。
    Days { days: Vec<u32>, last: bool },
    /// 何回目(1〜5、-1 は最後)のその曜日(0 = 日 … 6 = 土)。
    Nth { nth: i32, weekday: u32 },
    /// 何回目(1〜5、-1 は最後)の平日(月曜から金曜)。祝日は数えない。
    NthWeekday(i32),
}

/// 英語の頭の語。
const EN_DAILY: &str = "daily";
const EN_WEEKLY: &str = "weekly";
const EN_MONTHLY: &str = "monthly";
const EN_YEARLY: &str = "yearly";
const EN_EVERY: &str = "every";
const EN_LAST: &str = "last";
const EN_WEEKDAYS_WORD: &str = "weekdays";
const EN_WEEKDAY_WORD: &str = "weekday";
const EN_QUARTERLY: &str = "quarterly";
/// 英語の曜日(日曜から)。短い形と長い形。
const EN_WEEKDAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const EN_WEEKDAYS_LONG: [&str; 7] = [
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];
/// 英語の月(1月から)。短い形と長い形。
const EN_MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const EN_MONTHS_LONG: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
/// 英語の何回目。
const EN_ORDINALS: [&str; 5] = ["1st", "2nd", "3rd", "4th", "5th"];
/// 英語の `every` の単位(日・週・月・年)。
const EN_UNIT_DAYS: char = 'd';
const EN_UNIT_WEEKS: char = 'w';
const EN_UNIT_MONTHS: char = 'm';
const EN_UNIT_YEARS: char = 'y';

/// 日本語の頭の語と、日・月・末日・ごと・曜日の語(日曜から)。
const JA_DAILY: &str = "毎日";
const JA_WEEKLY: &str = "毎週";
const JA_MONTHLY: &str = "毎月";
const JA_YEARLY: &str = "毎年";
const JA_LAST: &str = "末日";
const JA_DAY: &str = "日";
const JA_MONTH: &str = "月";
const JA_EVERY: &str = "日ごと";
const JA_EVERY_WEEKS: &str = "週ごと";
const JA_EVERY_MONTHS: [&str; 5] = ["ヶ月ごと", "か月ごと", "カ月ごと", "ヵ月ごと", "ケ月ごと"];
const JA_EVERY_YEARS: &str = "年ごと";
const JA_WEEKDAYS_WORD: &str = "平日";
const JA_EVERY_OTHER_MONTH: &str = "隔月";
const JA_QUARTERLY: &str = "四半期ごと";
const JA_NTH: &str = "第";
const JA_FINAL: &str = "最終";
const JA_WEEKDAYS: [&str; 7] = ["日", "月", "火", "水", "木", "金", "土"];
const JA_WEEKDAY_TAILS: [&str; 2] = ["曜日", "曜"];
const JA_SEPARATORS: [char; 2] = ['、', '・'];

/// 平日(月曜から金曜)。
const WEEKDAYS: [u32; 5] = [1, 2, 3, 4, 5];
/// 月を順にたどる上限(400 年。2 月 29 日や第 5 曜日のように、まれにしか来ない回も見つける)。
const MAX_MONTHS: i64 = 12 * 400;

impl Rule {
    /// 決まりの文を読む。読めなければ None(空の文も None。空は呼び手が「決まりが無い」として先に見る)。
    pub fn parse(text: &str) -> Option<Rule> {
        let text = normalize(text);
        let words: Vec<&str> = text.split_whitespace().collect();
        let (&head, rest) = words.split_first()?;
        match head {
            EN_DAILY | JA_DAILY if rest.is_empty() => return Some(Rule::Daily),
            // routine.rule-aliases: 短い言い方は、長い形と同じ決まり。
            EN_WEEKDAYS_WORD | JA_WEEKDAYS_WORD if rest.is_empty() => {
                return Some(Rule::Weekly(WEEKDAYS.to_vec()));
            }
            EN_QUARTERLY | JA_QUARTERLY if rest.is_empty() => {
                return Some(every_months(3, (Vec::new(), false)));
            }
            JA_EVERY_OTHER_MONTH if rest.is_empty() => {
                return Some(every_months(2, (Vec::new(), false)));
            }
            EN_WEEKLY => return weekly(rest),
            EN_MONTHLY => return monthly(rest),
            EN_YEARLY => return yearly(rest),
            EN_EVERY => return every_en(rest),
            _ => {}
        }
        // 日本語の頭の語は、続きと空白なしで書いてもよい(`毎週月 木`・`毎年6月`)。
        if let Some(r) = head.strip_prefix(JA_WEEKLY) {
            return weekly(&with_head_rest(r, rest));
        }
        if let Some(r) = head.strip_prefix(JA_MONTHLY) {
            return monthly(&with_head_rest(r, rest));
        }
        if let Some(r) = head.strip_prefix(JA_YEARLY) {
            return yearly(&with_head_rest(r, rest));
        }
        if let Some(n) = head.strip_suffix(JA_EVERY_WEEKS) {
            return every_weeks(count(n)?, rest);
        }
        if let Some(n) = JA_EVERY_MONTHS.iter().find_map(|t| head.strip_suffix(t)) {
            return Some(every_months(count(n)?, month_days(rest)?));
        }
        if let Some(n) = head.strip_suffix(JA_EVERY_YEARS) {
            return rest.is_empty().then_some(Rule::EveryYears(count(n)?));
        }
        let compact = words.concat();
        let n = compact.strip_suffix(JA_EVERY)?;
        count(n).map(Rule::Every)
    }

    /// 起点の日が要る決まりか(`every` の仲間)。
    pub fn needs_start(&self) -> bool {
        matches!(
            self,
            Rule::Every(_)
                | Rule::EveryWeeks { .. }
                | Rule::EveryMonths { .. }
                | Rule::EveryYears(_)
        )
    }

    /// 今日 `today` までの一番新しい回の日(1970-01-01 からの日数)。今日より後の回は返さない。まだ回が無い
    /// (起点が今日より後・起点の要る決まりで起点が無い)なら None。
    pub fn latest(&self, start: Option<i64>, today: i64) -> Option<i64> {
        match self {
            Rule::Daily => Some(today),
            Rule::Weekly(days) => (0..7)
                .map(|k| today - k)
                .find(|d| days.contains(&(types::weekday_sun0(*d) as u32))),
            // 31 日の回は、31 日の無い月を挟むと 2 か月前になる(最も離れるのは 62 日)。
            Rule::Monthly { days, last } => (0..=62).map(|k| today - k).find(|d| {
                let (y, m, dd) = types::ymd(*d);
                days.contains(&dd) || (*last && dd == types::days_in_month(y, m))
            }),
            Rule::Every(n) => {
                let s = start?;
                (s <= today).then(|| s + (today - s) / n * n)
            }
            Rule::EveryWeeks { n, days } => {
                let s = start?;
                (0..=7 * n)
                    .map(|k| today - k)
                    .take_while(|d| *d >= s)
                    .find(|d| week_hit(*n, days, s, *d))
            }
            Rule::EveryMonths { .. } | Rule::EveryYears(_) | Rule::Calendar { .. } => {
                let s = if self.needs_start() {
                    Some(start?)
                } else {
                    None
                };
                let (y, m, _) = types::ymd(today);
                (0..MAX_MONTHS)
                    .map(|k| add_month(y, m, -k))
                    .take_while(|(yy, mm)| s.is_none_or(|s| month_index(*yy, *mm) >= month_of(s)))
                    .find_map(|(yy, mm)| {
                        self.hits(yy, mm, s)
                            .into_iter()
                            .rev()
                            .find(|d| *d <= today && s.is_none_or(|s| *d >= s))
                    })
            }
        }
    }

    /// routine.next-run: 今日 `today` 以後の一番近い回の日(今日が回の日なら今日)。起点の要る決まりで起点が無ければ None。
    pub fn next(&self, start: Option<i64>, today: i64) -> Option<i64> {
        match self {
            Rule::Daily => Some(today),
            Rule::Weekly(days) => (0..7)
                .map(|k| today + k)
                .find(|d| days.contains(&(types::weekday_sun0(*d) as u32))),
            // 31 日の回は、31 日の無い月を挟むと 2 か月先になる(最も離れるのは 62 日)。
            Rule::Monthly { days, last } => (0..=62).map(|k| today + k).find(|d| {
                let (y, m, dd) = types::ymd(*d);
                days.contains(&dd) || (*last && dd == types::days_in_month(y, m))
            }),
            Rule::Every(n) => {
                let s = start?;
                Some(if s >= today {
                    s
                } else {
                    s + (today - s + n - 1) / n * n
                })
            }
            Rule::EveryWeeks { n, days } => {
                let s = start?;
                let from = today.max(s);
                (0..=7 * n)
                    .map(|k| from + k)
                    .find(|d| week_hit(*n, days, s, *d))
            }
            Rule::EveryMonths { .. } | Rule::EveryYears(_) | Rule::Calendar { .. } => {
                let s = if self.needs_start() {
                    Some(start?)
                } else {
                    None
                };
                let from = s.map_or(today, |s| today.max(s));
                let (y, m, _) = types::ymd(from);
                (0..MAX_MONTHS)
                    .map(|k| add_month(y, m, k))
                    .find_map(|(yy, mm)| self.hits(yy, mm, s).into_iter().find(|d| *d >= from))
            }
        }
    }

    /// routine.rule-builder・routine.rule-rewrite: 同じ回の日になる1行の形。`ja` なら日本語の形、ほかは英語の形
    /// (`3ヶ月ごと 15日`・`every 3m 15`)。読み直すと同じ決まりになる(`Rule::parse(&r.text(ja)) == Some(r)`)。
    pub fn text(&self, ja: bool) -> String {
        let wd = |d: &u32| {
            if ja {
                JA_WEEKDAYS[*d as usize].to_string()
            } else {
                EN_WEEKDAYS[*d as usize].to_string()
            }
        };
        let days = |days: &[u32], last: bool| -> Vec<String> {
            let mut v: Vec<String> = days
                .iter()
                .map(|d| {
                    if ja {
                        format!("{d}{JA_DAY}")
                    } else {
                        d.to_string()
                    }
                })
                .collect();
            if last {
                v.push(if ja { JA_LAST } else { EN_LAST }.to_string());
            }
            v
        };
        let spec = |spec: &DaySpec| -> Vec<String> {
            let nth = |k: i32| match (ja, k) {
                (true, -1) => JA_FINAL.to_string(),
                (true, k) => format!("{JA_NTH}{k}"),
                (false, -1) => EN_LAST.to_string(),
                (false, k) => EN_ORDINALS[(k.clamp(1, 5) - 1) as usize].to_string(),
            };
            match spec {
                DaySpec::Days { days: d, last } => days(d, *last),
                DaySpec::Nth { nth: k, weekday } if ja => {
                    vec![format!(
                        "{}{}{}",
                        nth(*k),
                        JA_WEEKDAYS[*weekday as usize],
                        JA_WEEKDAY_TAILS[1]
                    )]
                }
                DaySpec::Nth { nth: k, weekday } => {
                    vec![nth(*k), EN_WEEKDAYS[*weekday as usize].to_string()]
                }
                DaySpec::NthWeekday(k) if ja => vec![format!("{}{JA_WEEKDAYS_WORD}", nth(*k))],
                DaySpec::NthWeekday(k) => vec![nth(*k), EN_WEEKDAY_WORD.to_string()],
            }
        };
        let join = |head: String, rest: Vec<String>| {
            if rest.is_empty() {
                head
            } else {
                format!("{head} {}", rest.join(" "))
            }
        };
        let every = |n: i64, ja_unit: &str, en_unit: char| {
            if ja {
                format!("{n}{ja_unit}")
            } else {
                format!("{EN_EVERY} {n}{en_unit}")
            }
        };
        match self {
            Rule::Daily => if ja { JA_DAILY } else { EN_DAILY }.to_string(),
            Rule::Weekly(d) if d[..] == WEEKDAYS => if ja {
                JA_WEEKDAYS_WORD
            } else {
                EN_WEEKDAYS_WORD
            }
            .to_string(),
            Rule::Weekly(d) => join(
                if ja { JA_WEEKLY } else { EN_WEEKLY }.to_string(),
                d.iter().map(wd).collect(),
            ),
            Rule::Monthly { days: d, last } => join(
                if ja { JA_MONTHLY } else { EN_MONTHLY }.to_string(),
                days(d, *last),
            ),
            Rule::Every(n) => every(*n, JA_EVERY, EN_UNIT_DAYS),
            Rule::EveryWeeks { n, days: d } => join(
                every(*n, JA_EVERY_WEEKS, EN_UNIT_WEEKS),
                d.iter().map(wd).collect(),
            ),
            Rule::EveryMonths { n, days: d, last } => join(
                every(*n, JA_EVERY_MONTHS[0], EN_UNIT_MONTHS),
                days(d, *last),
            ),
            Rule::EveryYears(n) => every(*n, JA_EVERY_YEARS, EN_UNIT_YEARS),
            Rule::Calendar { months, spec: sp } if months.is_empty() => join(
                if ja { JA_MONTHLY } else { EN_MONTHLY }.to_string(),
                spec(sp),
            ),
            Rule::Calendar { months, spec: sp } => {
                let mut rest: Vec<String> = months
                    .iter()
                    .map(|m| {
                        if ja {
                            format!("{m}{JA_MONTH}")
                        } else {
                            EN_MONTHS[(*m - 1) as usize].to_string()
                        }
                    })
                    .collect();
                // 日を書かない毎年の形は1日(routine.rule-yearly)。
                if *sp
                    != (DaySpec::Days {
                        days: vec![1],
                        last: false,
                    })
                {
                    rest.extend(spec(sp));
                }
                join(if ja { JA_YEARLY } else { EN_YEARLY }.to_string(), rest)
            }
        }
    }

    /// routine.rule-type: 今日 `today` 以後の回の日を `n` 個まで(小さい順)。起点の要る決まりで起点が無ければ空。
    pub fn upcoming(&self, start: Option<i64>, today: i64, n: usize) -> Vec<i64> {
        let mut out = Vec::new();
        let mut from = today;
        while out.len() < n {
            let Some(d) = self.next(start, from) else {
                break;
            };
            out.push(d);
            from = d + 1;
        }
        out
    }

    /// 月ごとに数える決まり(Calendar・EveryMonths・EveryYears)の、その月の回の日(小さい順)。
    fn hits(&self, y: i64, m: u32, start: Option<i64>) -> Vec<i64> {
        let dim = types::days_in_month(y, m);
        let on = |dd: u32| types::days_from_civil(y, m, dd);
        match self {
            Rule::Calendar { months, spec } => {
                if !months.is_empty() && !months.contains(&m) {
                    return Vec::new();
                }
                spec_days(spec, y, m).into_iter().map(on).collect()
            }
            Rule::EveryMonths { n, days, last } => {
                let Some(s) = start else {
                    return Vec::new();
                };
                let diff = month_index(y, m) - month_of(s);
                if diff < 0 || diff % n != 0 {
                    return Vec::new();
                }
                let spec = if days.is_empty() && !*last {
                    DaySpec::Days {
                        days: vec![types::ymd(s).2],
                        last: false,
                    }
                } else {
                    DaySpec::Days {
                        days: days.clone(),
                        last: *last,
                    }
                };
                spec_days(&spec, y, m).into_iter().map(on).collect()
            }
            Rule::EveryYears(n) => {
                let Some(s) = start else {
                    return Vec::new();
                };
                let (sy, sm, sd) = types::ymd(s);
                let diff = y - sy;
                if diff < 0 || diff % n != 0 || m != sm || sd > dim {
                    return Vec::new();
                }
                vec![on(sd)]
            }
            Rule::Daily
            | Rule::Weekly(_)
            | Rule::Monthly { .. }
            | Rule::Every(_)
            | Rule::EveryWeeks { .. } => Vec::new(),
        }
    }
}

/// 起点 `s` の週(月曜から)から N 週ごとの週で、曜日(空なら起点の曜日)に当たる日か。
fn week_hit(n: i64, days: &[u32], s: i64, d: i64) -> bool {
    if d < s {
        return false;
    }
    let wd = types::weekday_sun0(d) as u32;
    let ok_day = if days.is_empty() {
        wd == types::weekday_sun0(s) as u32
    } else {
        days.contains(&wd)
    };
    let monday = |x: i64| x - ((types::weekday_sun0(x) as i64 + 6) % 7);
    ok_day && ((monday(d) - monday(s)) / 7) % n == 0
}

/// その月の、日の決め方に当たる日(1〜31。小さい順)。
fn spec_days(spec: &DaySpec, y: i64, m: u32) -> Vec<u32> {
    let dim = types::days_in_month(y, m);
    let wd = |dd: u32| types::weekday_sun0(types::days_from_civil(y, m, dd)) as u32;
    // 何回目(1〜5、-1 は最後)を、候補の日の並びから選ぶ。その回目が無ければ空。
    let pick = |cands: Vec<u32>, nth: i32| -> Vec<u32> {
        let k = if nth < 0 {
            cands.len().checked_sub(nth.unsigned_abs() as usize)
        } else {
            (nth as usize).checked_sub(1)
        };
        k.and_then(|k| cands.get(k).copied()).into_iter().collect()
    };
    match spec {
        DaySpec::Days { days, last } => {
            let mut v: Vec<u32> = days.iter().copied().filter(|d| *d <= dim).collect();
            if *last && !v.contains(&dim) {
                v.push(dim);
            }
            v.sort_unstable();
            v
        }
        DaySpec::Nth { nth, weekday } => {
            pick((1..=dim).filter(|d| wd(*d) == *weekday).collect(), *nth)
        }
        DaySpec::NthWeekday(nth) => pick(
            (1..=dim).filter(|d| WEEKDAYS.contains(&wd(*d))).collect(),
            *nth,
        ),
    }
}

/// 年と月を、月の数え(年 × 12 + 月 - 1)にする。
fn month_index(y: i64, m: u32) -> i64 {
    y * 12 + i64::from(m) - 1
}

/// 日の月の数え。
fn month_of(d: i64) -> i64 {
    let (y, m, _) = types::ymd(d);
    month_index(y, m)
}

/// 年と月に k か月を足す(負なら引く)。
fn add_month(y: i64, m: u32, k: i64) -> (i64, u32) {
    let i = month_index(y, m) + k;
    (i.div_euclid(12), (i.rem_euclid(12) + 1) as u32)
}

/// 頭の語のすぐ後ろに続けて書いた語(`毎週月` の `月`)を、残りの語の前に足す。
fn with_head_rest<'a>(glued: &'a str, rest: &[&'a str]) -> Vec<&'a str> {
    let mut v = Vec::new();
    if !glued.is_empty() {
        v.push(glued);
    }
    v.extend_from_slice(rest);
    v
}

/// 全角の英数字・記号と全角の空白を半角にし、英字を小文字にし、`,`・`、`・`・` を空白にする。
fn normalize(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(u32::from(c) - 0xFEE0).unwrap_or(c),
            '\u{3000}' => ' ',
            c => c,
        })
        .map(|c| {
            if c == ',' || JA_SEPARATORS.contains(&c) {
                ' '
            } else {
                c
            }
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// 曜日の語(英語の短い形・長い形、日本語の `月`・`月曜`・`月曜日`)。
fn weekday(w: &str) -> Option<u32> {
    let ja = JA_WEEKDAY_TAILS
        .iter()
        .find_map(|t| w.strip_suffix(t))
        .unwrap_or(w);
    EN_WEEKDAYS
        .iter()
        .position(|x| *x == w)
        .or_else(|| EN_WEEKDAYS_LONG.iter().position(|x| *x == w))
        .or_else(|| JA_WEEKDAYS.iter().position(|x| *x == ja))
        .map(|k| k as u32)
}

/// 曜日の並び(小さい順、重なりなし。空もある)。知らない語があれば None。
fn weekdays(words: &[&str]) -> Option<Vec<u32>> {
    let mut days: Vec<u32> = words.iter().map(|w| weekday(w)).collect::<Option<_>>()?;
    days.sort_unstable();
    days.dedup();
    Some(days)
}

/// 毎週の曜日の並び。1つも無い・知らない語があれば None。
fn weekly(words: &[&str]) -> Option<Rule> {
    let days = weekdays(words)?;
    (!days.is_empty()).then_some(Rule::Weekly(days))
}

/// 何回目(英語の `1st`〜`5th`・`last`、日本語の `第1`〜`第5`・`最終`)。-1 は最後。
fn ordinal(w: &str) -> Option<i32> {
    if w == EN_LAST || w == JA_FINAL {
        return Some(-1);
    }
    if let Some(k) = EN_ORDINALS.iter().position(|x| *x == w) {
        return Some(k as i32 + 1);
    }
    let n: i32 = w.strip_prefix(JA_NTH)?.parse().ok()?;
    (1..=5).contains(&n).then_some(n)
}

/// 何回目の曜日か平日(`2nd tue`・`last weekday`・`第2火曜`・`第2 火曜`・`最終平日`)。1つだけ書ける。
fn nth_spec(words: &[&str]) -> Option<DaySpec> {
    let (nth, what) = match words {
        [a, b] => (ordinal(a)?, *b),
        // 日本語は続けて書いてよい(`第2火曜`・`最終金曜`・`第1平日`)。
        [a] => {
            let (head, tail) = split_ja_ordinal(a)?;
            (ordinal(head)?, tail)
        }
        _ => return None,
    };
    if what == EN_WEEKDAY_WORD || what == JA_WEEKDAYS_WORD {
        return Some(DaySpec::NthWeekday(nth));
    }
    Some(DaySpec::Nth {
        nth,
        weekday: weekday(what)?,
    })
}

/// `第2火曜` を `第2` と `火曜` に、`最終金曜` を `最終` と `金曜` に分ける。
fn split_ja_ordinal(w: &str) -> Option<(&str, &str)> {
    if let Some(rest) = w.strip_prefix(JA_FINAL) {
        return (!rest.is_empty()).then(|| w.split_at(JA_FINAL.len()));
    }
    let rest = w.strip_prefix(JA_NTH)?;
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let at = JA_NTH.len() + digits;
    (digits > 0 && at < w.len()).then(|| w.split_at(at))
}

/// 日の並び(1〜31。日本語は `1日`)と末日。知らない語・範囲の外の数があれば None。何も書かなければ空。
fn month_days(words: &[&str]) -> Option<(Vec<u32>, bool)> {
    let (mut days, mut last) = (Vec::new(), false);
    for w in words {
        if *w == EN_LAST || *w == JA_LAST {
            last = true;
            continue;
        }
        let n: u32 = w.strip_suffix(JA_DAY).unwrap_or(w).parse().ok()?;
        if !(1..=31).contains(&n) {
            return None;
        }
        days.push(n);
    }
    days.sort_unstable();
    days.dedup();
    Some((days, last))
}

/// 毎月の日と末日、または何回目の曜日・平日。1つも無い・知らない語・範囲の外の数があれば None。
fn monthly(words: &[&str]) -> Option<Rule> {
    if let Some(spec) = nth_spec(words) {
        return Some(Rule::Calendar {
            months: Vec::new(),
            spec,
        });
    }
    let (days, last) = month_days(words)?;
    (!days.is_empty() || last).then_some(Rule::Monthly { days, last })
}

/// 月の語(英語の `jan`〜`dec`・`january`〜`december`、日本語の `6月`)。
fn month(w: &str) -> Option<u32> {
    if let Some(k) = EN_MONTHS
        .iter()
        .position(|x| *x == w)
        .or_else(|| EN_MONTHS_LONG.iter().position(|x| *x == w))
    {
        return Some(k as u32 + 1);
    }
    let n: u32 = w.strip_suffix(JA_MONTH)?.parse().ok()?;
    (1..=12).contains(&n).then_some(n)
}

/// 毎年の決まり: 月の並び(1つ以上)のあとに、日と末日か、何回目の曜日・平日。どちらも無ければ1日。
fn yearly(words: &[&str]) -> Option<Rule> {
    let k = words.iter().take_while(|w| month(w).is_some()).count();
    if k == 0 {
        return None;
    }
    let mut months: Vec<u32> = words[..k].iter().filter_map(|w| month(w)).collect();
    months.sort_unstable();
    months.dedup();
    let rest = &words[k..];
    let spec = if rest.is_empty() {
        DaySpec::Days {
            days: vec![1],
            last: false,
        }
    } else if let Some(spec) = nth_spec(rest) {
        spec
    } else {
        let (days, last) = month_days(rest)?;
        DaySpec::Days { days, last }
    };
    Some(Rule::Calendar { months, spec })
}

/// `every` の続き: `3d`・`2w fri`・`3m 15`・`2y`(数と単位のあいだに空白を入れてもよい)。
fn every_en(rest: &[&str]) -> Option<Rule> {
    let (&first, more) = rest.split_first()?;
    let (word, more) = if first.chars().all(|c| c.is_ascii_digit()) {
        let (&unit, m) = more.split_first()?;
        (format!("{first}{unit}"), m)
    } else {
        (first.to_string(), more)
    };
    let unit = word.chars().last()?;
    let n = count(&word[..word.len() - unit.len_utf8()])?;
    match unit {
        EN_UNIT_DAYS => more.is_empty().then_some(Rule::Every(n)),
        EN_UNIT_WEEKS => every_weeks(n, more),
        EN_UNIT_MONTHS => Some(every_months(n, month_days(more)?)),
        EN_UNIT_YEARS => more.is_empty().then_some(Rule::EveryYears(n)),
        _ => None,
    }
}

/// N 週ごとの曜日(書かなければ起点の曜日)。
fn every_weeks(n: i64, words: &[&str]) -> Option<Rule> {
    Some(Rule::EveryWeeks {
        n,
        days: weekdays(words)?,
    })
}

/// N か月ごとの日と末日(書かなければ起点の日)。
fn every_months(n: i64, (days, last): (Vec<u32>, bool)) -> Rule {
    Rule::EveryMonths { n, days, last }
}

/// 1 以上の数。
fn count(n: &str) -> Option<i64> {
    let n: i64 = n.trim().parse().ok()?;
    (n >= 1).then_some(n)
}
