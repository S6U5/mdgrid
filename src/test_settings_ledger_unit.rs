//! 設定の台帳(screen.settings-ledger)。`[display]` の項目と `[look.style]` の部品を足すたびに、ここに1行書く。
//! 書かないと試験が落ちるので、「設定の画面から変えられるか」「同じものを動かす別の設定があるか」を、足すときに
//! 必ず決めることになる。決まりは docs/design.md「設定を足すときの決まり」。

use super::{Item, ITEMS, OVERRIDE_KEYS};
use crate::textfile;

/// 設定の画面(`o`)から変えられるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// 変えられる。
    Yes,
    /// ファイルにだけ書く(理由つき。文字や並びを打つ設定)。
    FileOnly(&'static str),
    /// 画面から変えられるべきだが、まだ無い(抜け。数は減らすだけで、増やさない)。
    Gap(&'static str),
}

struct Row {
    path: &'static str,
    screen: Screen,
    /// 同じものを動かす別の設定(道筋)。あれば、両方の文書の節に相手の名前を書く。
    overlaps: &'static [&'static str],
}

const fn row(path: &'static str, screen: Screen, overlaps: &'static [&'static str]) -> Row {
    Row {
        path,
        screen,
        overlaps,
    }
}

const TYPED: &str = "列の名前・正規表現・幅を打つ設定。画面には打つ欄を作らず、ファイルに書く";
const PARTS: &str = "見た目の区画は組(preset)を選ぶだけで、部品を1つずつ選ぶ行がまだ無い";

const LEDGER: &[Row] = &[
    row("display.row_numbers", Screen::Yes, &[]),
    row("display.zebra", Screen::Yes, &[]),
    row("display.column_lines", Screen::Yes, &["look.style.rules"]),
    row("display.header_lines", Screen::Yes, &["look.style.rules"]),
    row("display.tree_lines", Screen::Yes, &[]),
    row("display.group_gap", Screen::Yes, &["look.style.groups"]),
    row("display.tabs", Screen::Yes, &[]),
    row("display.search_bar", Screen::Yes, &[]),
    row("display.chips", Screen::Yes, &[]),
    row("display.buttons", Screen::Yes, &[]),
    row("display.bar_padding", Screen::Yes, &[]),
    row("display.top_padding", Screen::Yes, &[]),
    row("display.row_extra_lines", Screen::Yes, &[]),
    row("display.row_wrap", Screen::FileOnly(TYPED), &[]),
    row("display.column_width", Screen::FileOnly(TYPED), &[]),
    row("display.note_path", Screen::Yes, &[]),
    row("display.note_name", Screen::FileOnly(TYPED), &[]),
    row(
        "display.tab_wrap",
        Screen::Gap("真偽の設定なのに、表示の区画に行が無い"),
        &[],
    ),
    row(
        "display.tab_wrap_gap",
        Screen::Gap("真偽の設定なのに、表示の区画に行が無い"),
        &[],
    ),
    row("look.style.status", Screen::Gap(PARTS), &[]),
    row("look.style.tags", Screen::Gap(PARTS), &[]),
    row("look.style.check", Screen::Gap(PARTS), &[]),
    row("look.style.select", Screen::Gap(PARTS), &[]),
    row(
        "look.style.rules",
        Screen::Gap(PARTS),
        &["display.column_lines", "display.header_lines"],
    ),
    row("look.style.tabs", Screen::Gap(PARTS), &[]),
    row("look.style.frames", Screen::Gap(PARTS), &[]),
    row("look.style.band", Screen::Gap(PARTS), &[]),
    row("look.style.links", Screen::Gap(PARTS), &[]),
    row(
        "look.style.groups",
        Screen::Gap(PARTS),
        &["display.group_gap"],
    ),
    row("look.style.icons", Screen::Gap(PARTS), &[]),
];

/// 抜け(`Screen::Gap`)の数の上限。抜けを埋めたら減らす。増やさない。
const GAPS: usize = 13;

/// 表示の区画の項目の、設定の名前。項目を足すと、ここがコンパイルで止まる。
const fn key_of(item: Item) -> &'static str {
    match item {
        Item::RowNumbers => "row_numbers",
        Item::Zebra => "zebra",
        Item::ColumnLines => "column_lines",
        Item::HeaderLines => "header_lines",
        Item::GroupGap => "group_gap",
        Item::TreeLines => "tree_lines",
        Item::Tabs => "tabs",
        Item::SearchBar => "search_bar",
        Item::Buttons => "buttons",
        Item::BarPadding => "bar_padding",
        Item::TopPadding => "top_padding",
        Item::Chips => "chips",
        Item::RowExtraLines => "row_extra_lines",
        Item::NotePath => "note_path",
    }
}

fn find(path: &str) -> Option<&'static Row> {
    LEDGER.iter().find(|r| r.path == path)
}

#[test]
fn test_settings_ledger_lists_every_setting_once() {
    // [utest -> req~screen.settings-ledger~1] [display] の項目と [look.style] の部品は、どれも台帳に1行ずつある(足して台帳に書かないと落ちる)。
    let mut want: Vec<String> = OVERRIDE_KEYS
        .iter()
        .map(|k| format!("display.{k}"))
        .collect();
    want.extend(crate::style::KEYS.iter().map(|k| format!("look.style.{k}")));
    let mut got: Vec<String> = LEDGER.iter().map(|r| r.path.to_string()).collect();
    want.sort();
    got.sort();
    assert_eq!(
        got, want,
        "設定を足したら src/test_settings_ledger_unit.rs の LEDGER に1行足す(docs/design.md「設定を足すときの決まり」)"
    );
}

#[test]
fn test_settings_ledger_screen_matches_display_section() {
    // [utest -> req~screen.settings-ledger~1] 台帳で「画面から変えられる」とした [display] の項目は、表示の区画にあり、そうでない項目は無い。
    let on_screen: Vec<String> = ITEMS
        .iter()
        .map(|(i, _)| format!("display.{}", key_of(*i)))
        .collect();
    for r in LEDGER.iter().filter(|r| r.path.starts_with("display.")) {
        assert_eq!(
            r.screen == Screen::Yes,
            on_screen.iter().any(|p| p == r.path),
            "{}: 台帳の画面の欄と、表示の区画(ITEMS)が合わない",
            r.path
        );
    }
}

#[test]
fn test_settings_ledger_gaps_do_not_grow() {
    // [utest -> req~screen.settings-ledger~1] 抜け(画面から変えられるべきなのに無い設定)は、決めた数より増えない。理由が空の行も無い。
    let gaps = LEDGER
        .iter()
        .filter(|r| matches!(r.screen, Screen::Gap(_)))
        .count();
    assert!(
        gaps <= GAPS,
        "抜けが {gaps} 件(上限 {GAPS})。新しい設定は、画面に足すか、ファイルだけにする理由を書く"
    );
    assert_eq!(gaps, GAPS, "抜けを埋めたら GAPS も減らす");
    for r in LEDGER {
        if let Screen::FileOnly(why) | Screen::Gap(why) = r.screen {
            assert!(!why.is_empty(), "{}: 理由が空", r.path);
        }
    }
}

/// 設定の文書 `text` の、道筋 `path` の節(`look.style.*` は `look.style` の節)。
fn section<'a>(text: &'a str, path: &str) -> &'a str {
    let head = if path.starts_with("look.style.") {
        "### `look.style`".to_string()
    } else {
        format!("### `{path}`")
    };
    let at = text
        .find(&format!("{head}\n"))
        .unwrap_or_else(|| panic!("{head} の節が無い"));
    let rest = &text[at + head.len()..];
    &rest[..rest.find("\n### ").unwrap_or(rest.len())]
}

#[test]
fn test_settings_ledger_overlaps_are_mutual_and_documented() {
    // [utest -> req~screen.settings-ledger~1] 同じものを動かす設定は、台帳で互いを指し、設定の文書(英・日)の両方の節に相手の名前がある。
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let docs: Vec<(&str, String)> = ["docs/config.md", "docs/config.ja.md"]
        .into_iter()
        .map(|f| {
            (
                f,
                textfile::read_text(&root.join(f)).expect("設定の文書を読める"),
            )
        })
        .collect();
    for r in LEDGER {
        for other in r.overlaps {
            let back =
                find(other).unwrap_or_else(|| panic!("{}: 相手 {other} が台帳に無い", r.path));
            assert!(
                back.overlaps.contains(&r.path),
                "{} は {other} を指すが、{other} は {} を指していない",
                r.path,
                r.path
            );
            let name = other.rsplit('.').next().unwrap_or(other);
            for (file, text) in &docs {
                assert!(
                    section(text, r.path).contains(name),
                    "{file}: {} の節に、同じものを動かす設定 {other}(`{name}`)との関係が書いていない",
                    r.path
                );
            }
        }
    }
}
