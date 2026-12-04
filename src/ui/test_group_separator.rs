//! まとまりの区切りの形(設定 `[look.style] groups`。navigation.group-separator)の試験。
//!
//! 材料は4つのノート(status が done 2・todo 2)。status でまとめると、まとまりは done・todo の順。

use super::grid::Slot;
use super::test_screen::{app_of, buffer, ch, screen, Tmp};
use super::*;
use mdgrid::config::parse;
use mdgrid::settings::{Dir, Group};

fn open(name: &str, config: &str, color: ColorMode) -> (Tmp, App, Vec<String>) {
    let tmp = Tmp::new(name);
    for (n, s) in [
        ("a.md", "todo"),
        ("b.md", "done"),
        ("c.md", "todo"),
        ("d.md", "done"),
    ] {
        tmp.write(n, &format!("---\nstatus: {s}\n---\n"));
    }
    let mut a = app_of(&tmp, color);
    let (c, warnings) = parse(config).unwrap();
    a.configure(&c);
    a.settings.group = Group::By {
        col: "status".into(),
        dir: Dir::Asc,
        hide_empty: false,
    };
    a.refresh();
    a.row = 0;
    a.top = 0;
    (tmp, a, warnings)
}

/// 表の行(slot の順)の字。
fn table(a: &App) -> Vec<String> {
    let s = screen(a);
    let dy = view::data_y(a);
    s.lines()
        .skip(dy)
        .take(a.slots.len())
        .map(str::to_string)
        .collect()
}

fn head_at(a: &App, g: usize) -> usize {
    a.slots.iter().position(|s| *s == Slot::Head(g)).unwrap()
}

#[test]
fn test_group_separator_default_plain() {
    // [utest -> req~navigation.group-separator~1] groups を書かなければ、線も帯も無い今までの画面。
    let (_t, a, w) = open("gsep0", "", ColorMode::None);
    assert!(w.is_empty(), "{w:?}");
    assert!(!a.slots.contains(&Slot::Gap));
    for l in table(&a) {
        assert!(!l.contains('─'), "{l}");
    }
}

#[test]
fn test_group_separator_rule_above_second_heading() {
    // [utest -> req~navigation.group-separator~1] "rule": 2つ目の見出しのすぐ上に幅いっぱいの横線が1本。1つ目の上には無く、横線の行は j で飛ばす。
    let (_t, mut a, w) = open(
        "gsep1",
        "[look.style]\ngroups = \"rule\"\n",
        ColorMode::None,
    );
    assert!(w.is_empty(), "{w:?}");
    let t = table(&a);
    let second = head_at(&a, 1);
    assert_eq!(head_at(&a, 0), 0, "1つ目の見出しの上には何も無い");
    assert_eq!(a.slots[second - 1], Slot::Gap);
    let rule = t[second - 1].trim_end();
    assert!(
        rule.chars().count() >= 70 && rule.chars().all(|c| c == '─'),
        "{rule:?}"
    );
    assert_eq!(t.iter().filter(|l| l.contains('─')).count(), 1, "{t:?}");
    // 横線の行は選べない。
    a.row = second - 2;
    ch(&mut a, 'j');
    assert_eq!(a.row, second);
}

#[test]
fn test_group_separator_band_colors_headings() {
    // [utest -> req~navigation.group-separator~1] "band": 選んでいない見出しの行も、行の幅いっぱいに淡い地の色。
    let (_t, mut a, _) = open("gsep2", "[look.style]\ngroups = \"band\"\n", ColorMode::Rgb);
    let (_t0, mut plain, _) = open("gsep2p", "", ColorMode::Rgb);
    // 1つ目の見出し(選んでいる)でなく、2つ目の見出しを見る。
    a.row = 1;
    plain.row = 1;
    let y = (view::data_y(&a) + head_at(&a, 1)) as u16;
    let buf = buffer(&a);
    let base = buffer(&plain);
    let bg = buf[(2u16, y)].bg;
    assert_ne!(bg, base[(2u16, y)].bg, "見出しの行に地の色が付く");
    assert_eq!(buf[(60u16, y)].bg, bg, "行の右の方まで同じ地");
    // ノートの行には付かない。
    assert_eq!(buf[(60u16, y + 1)].bg, base[(60u16, y + 1)].bg);
    assert!(!a.slots.contains(&Slot::Gap));
}

#[test]
fn test_group_separator_band_without_color_draws_rule() {
    // [utest -> req~navigation.group-separator~1] "band" を色を使わない表示で → "rule" と同じ横線。
    let (_t, a, _) = open(
        "gsep3",
        "[look.style]\ngroups = \"band\"\n",
        ColorMode::None,
    );
    let (_t2, rule, _) = open(
        "gsep3r",
        "[look.style]\ngroups = \"rule\"\n",
        ColorMode::None,
    );
    assert_eq!(table(&a), table(&rule));
    assert!(table(&a).iter().any(|l| l.contains('─')));
}

#[test]
fn test_group_separator_fill_after_heading_text() {
    // [utest -> req~navigation.group-separator~1] "fill": 選んでいない見出しの行は、字のあとに空白1つを置いて右の端まで `─`。
    let (_t, mut a, _) = open(
        "gsep4",
        "[look.style]\ngroups = \"fill\"\n",
        ColorMode::None,
    );
    a.row = 1;
    let t = table(&a);
    let l = t[head_at(&a, 1)].trim_end();
    assert!(l.contains("todo") && l.contains("件) ─"), "{l}");
    assert!(l.ends_with('─'), "{l}");
    assert!(l.chars().count() >= 70, "{l}");
    // ノートの行と空きには線が無い。
    assert_eq!(t.iter().filter(|x| x.contains('─')).count(), 2, "{t:?}");
}

#[test]
fn test_group_separator_rule_ascii_with_ambiguous_wide() {
    // [utest -> req~navigation.group-separator~1] 幅があいまいな字を全角で数える設定では、横線は `-` で、行の幅を超えない。
    let (_t, a, _) = open(
        "gsep5",
        "[terminal]\nambiguous_wide = true\n\n[look.style]\ngroups = \"rule\"\n",
        ColorMode::None,
    );
    let t = table(&a);
    let rule = t[head_at(&a, 1) - 1].trim_end();
    assert!(
        rule.len() >= 70 && rule.chars().all(|c| c == '-'),
        "{rule:?}"
    );
    assert!(rule.len() <= 80, "{}", rule.len());
}

#[test]
fn test_group_separator_bad_value_warns() {
    // [utest -> req~navigation.group-separator~1] 知らない値は look.style.groups を言う警告を出し、既定("plain")で描く。
    let (_t, a, w) = open(
        "gsep6",
        "[look.style]\ngroups = \"dots\"\n",
        ColorMode::None,
    );
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("look.style.groups"), "{w:?}");
    assert!(table(&a).iter().all(|l| !l.contains('─')));
}
