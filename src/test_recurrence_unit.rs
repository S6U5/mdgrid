//! 足した決まりの形(specs/requirements/routine.md の routine.rule-every-weeks から routine.rule-both-languages まで)の
//! 試験: 決まりの読み・今日までの一番新しい回・今日以後の一番近い回。期待値は要求の受け入れの例と、python-dateutil の
//! rrule(RFC 5545)で作った答えの表 tests/golden/recurrence.tsv(作り方は tools/recurrence_golden.py)から取った。
//! 回のノートを作るほうは src/test_routine_unit.rs と tests/test_routine_e2e.rs、式の `nextRun()` は
//! src/test_methods_unit.rs。

use crate::recurrence::Rule;
use crate::types::{format_date, parse_date};

const TODAY: &str = "2026-11-24";

fn day(s: &str) -> i64 {
    parse_date(s).unwrap_or_else(|| panic!("日付 {s} が読めない"))
}

fn rule(text: &str) -> Rule {
    Rule::parse(text).unwrap_or_else(|| panic!("決まり {text} が読めない"))
}

/// 今日 `today` の、決まり `text`(起点 `start`)の一番新しい回の日。
fn latest_at(text: &str, start: Option<&str>, today: &str) -> Option<String> {
    rule(text)
        .latest(start.map(day), day(today))
        .map(format_date)
}

fn latest(text: &str, start: Option<&str>) -> Option<String> {
    latest_at(text, start, TODAY)
}

/// 今日 `TODAY` の、決まり `text`(起点 `start`)の今日以後の一番近い回の日。
fn next(text: &str, start: Option<&str>) -> Option<String> {
    rule(text).next(start.map(day), day(TODAY)).map(format_date)
}

/// 今日以後の回の日を `n` 個(一番近い回の翌日から次を探す)。
fn next_n(text: &str, start: Option<&str>, n: usize) -> Vec<String> {
    let r = rule(text);
    let mut out = Vec::new();
    let mut from = day(TODAY);
    while out.len() < n {
        let Some(d) = r.next(start.map(day), from) else {
            break;
        };
        out.push(format_date(d));
        from = d + 1;
    }
    out
}

// ---- routine.rule-every-weeks ----

#[test]
fn test_rule_every_weeks_counts_weeks_from_the_start() {
    // [utest -> req~routine.rule-every-weeks~1] `start: 2026-11-06`・`every 2w fri` → 2026-11-20(11-06・11-20・12-04)。
    assert_eq!(
        latest("every 2w fri", Some("2026-11-06")).as_deref(),
        Some("2026-11-20")
    );
    // 起点の曜日を書かない `2週ごと` は起点の火曜から2週ごと → 今日の 2026-11-24。
    assert_eq!(
        latest("2週ごと", Some("2026-11-10")).as_deref(),
        Some("2026-11-24")
    );
    // 11-02 の週と 11-16 の週の月・木。11-23 の週は回が無いので 11-19。
    assert_eq!(
        latest("every 2w mon thu", Some("2026-11-02")).as_deref(),
        Some("2026-11-19")
    );
    // 観点: 境界。起点が週の途中(水曜)なら、その週の起点より前の月曜は回にならない。
    assert_eq!(
        latest_at("every 2w mon thu", Some("2026-11-04"), "2026-11-04"),
        None
    );
    assert_eq!(
        latest_at("every 2w mon thu", Some("2026-11-04"), "2026-11-05").as_deref(),
        Some("2026-11-05")
    );
}

// ---- routine.rule-every-months ----

#[test]
fn test_rule_every_months_counts_months_from_the_start() {
    // [utest -> req~routine.rule-every-months~1] `start: 2026-08-15`・`3ヶ月ごと` → 2026-11-15。
    assert_eq!(
        latest("3ヶ月ごと", Some("2026-08-15")).as_deref(),
        Some("2026-11-15")
    );
    // `start: 2026-07-01`・`every 3m 15` → 2026-10-15(07-15・10-15・2027-01-15)。
    assert_eq!(
        latest("every 3m 15", Some("2026-07-01")).as_deref(),
        Some("2026-10-15")
    );
    // `start: 2026-05-31`・`3ヶ月ごと` → 2026-08-31(11 月には 31 日が無い)、次は 2027-05-31。
    assert_eq!(
        latest("3ヶ月ごと", Some("2026-05-31")).as_deref(),
        Some("2026-08-31")
    );
    assert_eq!(
        next("3ヶ月ごと", Some("2026-05-31")).as_deref(),
        Some("2027-05-31")
    );
    // 観点: 同じ意味の語。`か月`・`カ月`・`ヵ月` も `ヶ月` と同じ。
    for ja in ["3か月ごと", "3カ月ごと", "3ヵ月ごと", "every 3m"] {
        assert_eq!(Rule::parse(ja), Rule::parse("3ヶ月ごと"), "{ja}");
    }
}

// ---- routine.rule-nth-weekday ----

#[test]
fn test_rule_nth_weekday_of_the_month() {
    // [utest -> req~routine.rule-nth-weekday~1] `毎月 第2火曜` → 2026-11-10。
    assert_eq!(latest("毎月 第2火曜", None).as_deref(), Some("2026-11-10"));
    // `monthly last fri` → 2026-10-30(11 月の 11-27 はまだ)。
    assert_eq!(
        latest("monthly last fri", None).as_deref(),
        Some("2026-10-30")
    );
    // `monthly 5th tue` → 2026-09-29(10 月と 11 月には第5火曜が無い)。
    assert_eq!(
        latest("monthly 5th tue", None).as_deref(),
        Some("2026-09-29")
    );
    // 観点: 書き方の揺れ。続けて書いても、分けて書いても、`曜日` まで書いても同じ。
    for ja in [
        "毎月第2火曜",
        "毎月 第2 火曜",
        "毎月 第2火曜日",
        "毎月 第2火",
    ] {
        assert_eq!(Rule::parse(ja), Rule::parse("monthly 2nd tue"), "{ja}");
    }
}

// ---- routine.rule-yearly ----

#[test]
fn test_rule_yearly_months() {
    // [utest -> req~routine.rule-yearly~1] 受け入れの例の5つ。
    assert_eq!(
        latest("毎年 6月 9月 12月 15日", None).as_deref(),
        Some("2026-09-15")
    );
    assert_eq!(
        latest("yearly mar last fri", None).as_deref(),
        Some("2026-03-27")
    );
    // 2025 年と 2026 年には 2 月 29 日が無い。
    assert_eq!(latest("yearly feb 29", None).as_deref(), Some("2024-02-29"));
    assert_eq!(latest("毎年 9月 末日", None).as_deref(), Some("2026-09-30"));
    // 日を書かないと1日。
    assert_eq!(
        latest("毎年 6月 9月 12月", None).as_deref(),
        Some("2026-09-01")
    );
    // 観点: 長い月の名前と短い月の名前は同じ。
    assert_eq!(
        Rule::parse("yearly june september december 15"),
        Rule::parse("yearly jun sep dec 15")
    );
}

// ---- routine.rule-every-years ----

#[test]
fn test_rule_every_years_from_the_start() {
    // [utest -> req~routine.rule-every-years~1] `start: 2025-06-10`・`2年ごと` → 2025-06-10、次は 2027-06-10。
    assert_eq!(
        latest("2年ごと", Some("2025-06-10")).as_deref(),
        Some("2025-06-10")
    );
    assert_eq!(
        next("2年ごと", Some("2025-06-10")).as_deref(),
        Some("2027-06-10")
    );
    // 観点: 境界。起点が 2 月 29 日なら、2 月 29 日の無い年には回が無い。
    assert_eq!(
        next("every 1y", Some("2024-02-29")).as_deref(),
        Some("2028-02-29")
    );
}

// ---- routine.rule-weekday-in-month ----

#[test]
fn test_rule_weekday_in_month() {
    // [utest -> req~routine.rule-weekday-in-month~1] `毎月 最終平日` → 2026-10-30、`monthly 1st weekday` → 2026-11-02。
    assert_eq!(latest("毎月 最終平日", None).as_deref(), Some("2026-10-30"));
    assert_eq!(next("毎月 最終平日", None).as_deref(), Some("2026-11-30"));
    assert_eq!(
        latest("monthly 1st weekday", None).as_deref(),
        Some("2026-11-02")
    );
    assert_eq!(
        Rule::parse("毎月 第1平日"),
        Rule::parse("monthly 1st weekday")
    );
}

// ---- routine.rule-aliases ----

#[test]
fn test_rule_aliases_are_the_long_forms() {
    // [utest -> req~routine.rule-aliases~1] 今日 2026-11-22(日)の `平日` → 2026-11-20(金)。
    assert_eq!(
        latest_at("平日", None, "2026-11-22").as_deref(),
        Some("2026-11-20")
    );
    // `start: 2026-07-10`・`隔月` → 2026-11-10。
    assert_eq!(
        latest("隔月", Some("2026-07-10")).as_deref(),
        Some("2026-11-10")
    );
    for (short, long) in [
        ("weekdays", "weekly mon tue wed thu fri"),
        ("平日", "weekly mon tue wed thu fri"),
        ("隔月", "every 2m"),
        ("quarterly", "every 3m"),
        ("四半期ごと", "every 3m"),
    ] {
        assert_eq!(Rule::parse(short), Rule::parse(long), "{short}");
    }
}

// ---- routine.rule-more-forms-next-run(決まりの側) ----

#[test]
fn test_rule_more_forms_next_dates() {
    // [utest -> req~routine.rule-more-forms-next-run~1] 足した形の、今日以後の一番近い回の日。
    assert_eq!(next("monthly 5th tue", None).as_deref(), Some("2026-12-29"));
    assert_eq!(
        next("毎年 6月 9月 12月 15日", None).as_deref(),
        Some("2026-12-15")
    );
    assert_eq!(
        next("every 2w fri", Some("2026-11-06")).as_deref(),
        Some("2026-12-04")
    );
    // routine.rule-type の受け入れの例の3回(セルを直すあいだに出す日)。
    assert_eq!(
        next_n("毎月 第2火曜", None, 3),
        ["2026-12-08", "2027-01-12", "2027-02-09"]
    );
}

// ---- routine.rule-calendar-days ----

#[test]
fn test_rule_counts_calendar_days_without_time() {
    // [utest -> req~routine.rule-calendar-days~1] 夏時間の始まる 2026-03-08 を挟んでも、`start: 2026-03-02`・
    // `every 7d` の今日 2026-03-10 の回は 2026-03-09。日は時刻もタイムゾーンも持たない日数で数える(環境の
    // タイムゾーンを America/New_York にして `--runs` で確かめるのは tests/test_routine_e2e.rs)。
    assert_eq!(
        latest_at("every 7d", Some("2026-03-02"), "2026-03-10").as_deref(),
        Some("2026-03-09")
    );
    assert_eq!(
        latest_at("every 1w", Some("2026-03-02"), "2026-03-10").as_deref(),
        Some("2026-03-09")
    );
}

// ---- routine.rule-both-languages ----

#[test]
fn test_rule_both_languages_read_the_same() {
    // [utest -> req~routine.rule-both-languages~1] 英語の形と日本語の形は同じ決まり(同じ回の日)。
    for (ja, en) in [
        ("3ヶ月ごと", "every 3m"),
        ("3ヶ月ごと 15日", "every 3m 15"),
        ("6ヶ月ごと 末日", "every 6m last"),
        ("2週ごと 金", "every 2w fri"),
        ("2週ごと 月曜 木曜", "every 2w mon thu"),
        ("2年ごと", "every 2y"),
        ("毎月 第2火曜", "monthly 2nd tue"),
        ("毎月 最終金曜", "monthly last fri"),
        ("毎月 最終平日", "monthly last weekday"),
        ("毎年 6月 9月 12月 15日", "yearly jun sep dec 15"),
        ("毎年 3月 最終金曜", "yearly mar last fri"),
        ("毎年 9月 末日", "yearly sep last"),
        ("毎年 6月", "yearly jun"),
        ("平日", "weekdays"),
        ("四半期ごと", "quarterly"),
    ] {
        let (a, b) = (Rule::parse(ja), Rule::parse(en));
        assert!(a.is_some(), "{ja} が読めない");
        assert_eq!(a, b, "{ja} と {en}");
    }
    // 受け入れの例: 日本語の画面でも `monthly 2nd tue` と `毎月 第2火曜` はどちらも 2026-11-10。
    assert_eq!(
        latest("monthly 2nd tue", None),
        latest("毎月 第2火曜", None)
    );
    // 観点: 全角の英数字と読点。
    assert_eq!(Rule::parse("ｅｖｅｒｙ　３ｍ"), Rule::parse("every 3m"));
    assert_eq!(
        Rule::parse("毎年 6月、9月、12月 15日"),
        Rule::parse("yearly jun sep dec 15")
    );
}

// ---- routine.rule-more-forms-unreadable(決まりの側) ----

#[test]
fn test_rule_more_forms_unreadable_values() {
    // [utest -> req~routine.rule-more-forms-unreadable~1] 足した形の書き誤りは読めない。
    for bad in [
        "every 0m",
        "every 0w",
        "every 2x",
        "every 2w someday",
        "every 3m 32",
        "every 2y 15",
        "monthly 6th tue",
        "monthly 2nd",
        "monthly 2nd tue 15",
        "毎月 第6火曜",
        "毎月 第2",
        "yearly",
        "yearly 13月",
        "毎年 13月",
        "yearly jun 32",
        "yearly jun someday",
        "0ヶ月ごと",
        "3ヶ月ごと 火",
        "2週ごと 15日",
        "2年ごと 6月",
        "weekdays mon",
        "隔月 15日",
    ] {
        assert_eq!(Rule::parse(bad), None, "{bad} を読んだ");
    }
    // `every 2w` で起点が無ければ、回の日は無い(回を作らず理由を出すのは routine.rs)。
    let r = rule("every 2w");
    assert!(r.needs_start());
    assert_eq!(r.latest(None, day(TODAY)), None);
    assert_eq!(r.next(None, day(TODAY)), None);
}

// ---- 答えの表(python-dateutil の rrule) ----

#[test]
fn test_rule_matches_the_rrule_golden_table() {
    // [utest -> req~routine.rule-every-weeks~1] [utest -> req~routine.rule-every-months~1]
    // [utest -> req~routine.rule-nth-weekday~1] [utest -> req~routine.rule-yearly~1]
    // [utest -> req~routine.rule-every-years~1] [utest -> req~routine.rule-weekday-in-month~1]
    // [utest -> req~routine.rule-aliases~1] [utest -> req~routine.rule-more-forms-next-run~1]
    // 2026 年から 2035 年までの今日について、一番新しい回と一番近い回が RFC 5545 の答えと同じ。
    let table = include_str!("../tests/golden/recurrence.tsv");
    let opt = |s: &str| (s != "-").then(|| s.to_string());
    let mut checked = 0;
    let mut wrong = Vec::new();
    for line in table
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [text, start, today, want_latest, want_next] = f[..] else {
            panic!("表の行の形が違う: {line}");
        };
        let r = rule(text);
        let (start, today) = (opt(start).map(|s| day(&s)), day(today));
        let got = (
            r.latest(start, today).map(format_date),
            r.next(start, today).map(format_date),
        );
        if got != (opt(want_latest), opt(want_next)) {
            wrong.push(format!("{line} → {got:?}"));
        }
        checked += 1;
    }
    assert!(checked > 4000, "表の行が少ない: {checked}");
    assert!(
        wrong.is_empty(),
        "{} 行が違う:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}

// ---- routine.rule-type-writes(値の読み) ----

#[test]
fn test_rule_type_writes_read_only_readable_rules() {
    // [utest -> req~routine.rule-type-writes~1] 型が `recurrence` の列の書き込みは、読める決まりだけを打ったままの
    // 文字で書き、読めない決まりは書かない。書いた決まりには次の3回の日の1行を添える。
    use crate::newnote::typed;
    use crate::types::Kind;
    use crate::writeback::NewValue;
    assert_eq!(
        typed(Kind::Recurrence, "毎月 第2火曜"),
        Some(NewValue::Str("毎月 第2火曜".into()))
    );
    assert_eq!(typed(Kind::Recurrence, "毎週かも"), None);
    assert_eq!(typed(Kind::Recurrence, "月の終わりごろ"), None);
    let line = crate::recurrence::next_runs_line("繰り返し", "毎月 第2火曜", day(TODAY)).unwrap();
    for d in ["2026-12-08", "2027-01-12", "2027-02-09"] {
        assert!(line.contains(d) && line.contains("繰り返し"), "{line}");
    }
    // 起点の要る決まりは、起点が分からないので日を添えない。
    assert_eq!(
        crate::recurrence::next_runs_line("繰り返し", "every 3m", day(TODAY)),
        None
    );
}

// ---- 決まりを書く形(組み立ての窓と書き直しが使う) ----

#[test]
fn test_rule_text_reads_back_as_the_same_rule() {
    // routine.rule-builder・routine.rule-rewrite の下ごしらえ: 決まりの日本語の形と英語の形は、読み直すと同じ決まり。
    // 答えの表の決まりと、受け入れの例の形を全部。
    let table = include_str!("../tests/golden/recurrence.tsv");
    let mut rules: Vec<&str> = table
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter_map(|l| l.split('\t').next())
        .collect();
    rules.extend([
        "毎月 末日",
        "monthly 31",
        "毎年 9月 末日",
        "every 2w",
        "every 6m last",
    ]);
    for text in rules {
        let r = rule(text);
        for ja in [true, false] {
            let out = r.text(ja);
            assert_eq!(Rule::parse(&out).as_ref(), Some(&r), "{text} → {out}");
        }
    }
    assert_eq!(rule("every 3m 15").text(true), "3ヶ月ごと 15日");
    assert_eq!(rule("3ヶ月ごと 15日").text(false), "every 3m 15");
    assert_eq!(rule("monthly 2nd mon").text(true), "毎月 第2月曜");
    assert_eq!(
        rule("毎年 6月 9月 12月 15日").text(false),
        "yearly jun sep dec 15"
    );
    assert_eq!(rule("毎年 6月").text(true), "毎年 6月");
    assert_eq!(rule("weekly mon tue wed thu fri").text(true), "平日");
}
