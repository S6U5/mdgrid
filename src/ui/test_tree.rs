//! 親子のノートを字下げして並べ、z で畳む(NV-27)。

use super::keymap::Mode;
use super::settings::Sec;
use super::test_screen::{ch, make, press, screen, Tmp};
use super::*;
use mdgrid::settings::{Cond, Dir, Op};
use ratatui::crossterm::event::KeyCode;

/// 設計の下に画面(その下に部品)と API。メモは親なし。
fn notes(name: &str) -> (Tmp, App) {
    make(
        name,
        &[
            ("設計.md", "---\nstatus: doing\n---\n"),
            (
                "画面.md",
                "---\nparent: \"[[設計]]\"\nstatus: todo\nn: 1\n---\n",
            ),
            (
                "API.md",
                "---\nparent: \"[[設計]]\"\nstatus: todo\nn: 2\n---\n",
            ),
            (
                "部品.md",
                "---\nparent:\n  - \"[[画面]]\"\nstatus: done\n---\n",
            ),
            ("メモ.md", "---\nstatus: done\n---\n"),
        ],
    )
}

fn tree_on(a: &mut App) {
    a.settings.tree = Some("parent".into());
    a.regrid = true;
    a.refresh_if_needed();
}

/// 表の行の名前の欄(字下げと印を含む。右の空白は除く)。
fn names(a: &App) -> Vec<String> {
    let lay = super::view::layout(a);
    let (x0, w) = (lay.label_x(), lay.label_w);
    screen(a)
        .lines()
        .filter(|l| l.contains("todo") || l.contains("done") || l.contains("doing"))
        .filter(|l| !l.contains("status"))
        .map(|l| {
            let mut col = 0;
            let mut out = String::new();
            for c in l.chars() {
                let cw = super::width::width(&c.to_string());
                if col >= x0 && col + cw <= x0 + w {
                    out.push(c);
                }
                col += cw;
            }
            out.trim_end().to_string()
        })
        .collect()
}

#[test]
fn test_nv_27_indent_under_parent() {
    // [utest -> req~navigation.parent-child-rows~1, req~navigation.parent-child-indent~3] 設計の下に画面・その下に部品(リストの先頭のリンク)・API。
    // 子の無い行も ▾ の2桁を空けるので、名前の前は設計とメモが2桁、画面と API が4桁、部品が6桁。
    let (_t, mut a) = notes("nv27a");
    tree_on(&mut a);
    let n = names(&a);
    let at = |s: &str| {
        n.iter()
            .position(|x| {
                x.trim_start_matches(['▾', '▸', ' ', '├', '└', '│', '─'])
                    .split(" (")
                    .next()
                    == Some(s)
            })
            .unwrap()
    };
    assert!(n.contains(&"▾ 設計 (2)".to_string()), "{n:?}");
    assert!(n.contains(&"└─▾ 画面 (1)".to_string()), "{n:?}");
    assert!(n.contains(&"  └── 部品".to_string()), "{n:?}");
    assert!(n.contains(&"├── API".to_string()), "{n:?}");
    assert!(at("設計") < at("画面") && at("画面") < at("部品"), "{n:?}");
    assert!(at("設計") < at("API"), "{n:?}");
    assert!(n.contains(&"  メモ".to_string()), "{n:?}");
}

#[test]
fn test_nv_27_sort_within_siblings() {
    // [utest -> req~navigation.parent-child-sibling-order~1] 並べ替えは兄弟の中で効く: n の昇順と降順で API と画面の順が入れ替わり、子はいつも親の下。
    let (_t, mut a) = notes("nv27b");
    tree_on(&mut a);
    a.set_sorts(vec![("n".into(), Dir::Asc)]);
    let asc = names(&a);
    a.set_sorts(vec![("n".into(), Dir::Desc)]);
    let desc = names(&a);
    let pos = |n: &Vec<String>, s: &str| n.iter().position(|x| x.contains(s)).unwrap();
    assert_ne!(
        pos(&asc, "API") < pos(&asc, "画面"),
        pos(&desc, "API") < pos(&desc, "画面"),
        "{asc:?} {desc:?}"
    );
    for n in [&asc, &desc] {
        assert!(
            pos(n, "設計") < pos(n, "API") && pos(n, "設計") < pos(n, "画面"),
            "{n:?}"
        );
        assert_eq!(pos(n, "部品"), pos(n, "画面") + 1, "{n:?}");
    }
}

#[test]
fn test_nv_27_shift_z_folds_and_unfolds() {
    // [utest -> req~navigation.parent-child-fold~3] 設計で Z → 子孫が隠れて ▸ 設計。もう一度 Z → 戻る。子の無い行は理由。
    let (_t, mut a) = notes("nv27c");
    tree_on(&mut a);
    let total = a.slots.len();
    let i = (0..a.slots.len())
        .find(|&i| matches!(a.slots[i], super::grid::Slot::Row(r) if a.src.label(&a.rows[r]).contains("設計")))
        .unwrap();
    a.row = i;
    ch(&mut a, 'Z');
    assert_eq!(a.slots.len(), total - 3);
    assert!(
        names(&a).contains(&"▸ 設計 (2)".to_string()),
        "{:?}",
        names(&a)
    );
    assert!(!names(&a).iter().any(|n| n.ends_with("部品")));
    ch(&mut a, 'Z');
    assert_eq!(a.slots.len(), total);
    // 葉(部品)で Z。
    let j = (0..a.slots.len())
        .find(|&i| matches!(a.slots[i], super::grid::Slot::Row(r) if a.src.label(&a.rows[r]).contains("部品")))
        .unwrap();
    a.row = j;
    ch(&mut a, 'Z');
    assert_eq!(a.message.as_deref(), Some("この行に子の行は無い"));
}

#[test]
fn test_nv_27_missing_parent_goes_top_and_off_restores() {
    // [utest -> req~navigation.parent-child-orphans~3, req~navigation.parent-child-indent~3] 設計を絞り込みで外す → 画面と API が一番上の段(行は落ちない)。親子をオフ → 字下げも ▾ の空きも無い。
    let (_t, mut a) = notes("nv27d");
    tree_on(&mut a);
    a.settings.filters = vec![Cond {
        col: "status".into(),
        op: Op::Drop(vec![Some("doing".into())]),
    }];
    a.regrid = true;
    a.refresh_if_needed();
    let n = names(&a);
    assert!(n.contains(&"▾ 画面 (1)".to_string()), "{n:?}");
    assert!(n.contains(&"  API".to_string()), "{n:?}");
    assert!(n.contains(&"└── 部品".to_string()), "{n:?}");
    a.settings.tree = None;
    a.regrid = true;
    a.refresh_if_needed();
    assert!(
        names(&a)
            .iter()
            .all(|x| !x.starts_with(' ') && !x.contains('▾')),
        "{:?}",
        names(&a)
    );
}

#[test]
fn test_nv_27_settings_section_turns_on() {
    // [utest -> req~navigation.parent-child-rows~1] 設定の画面の「親子」の区画: 左に「親子 —」。Enter でオン → 上に「未反映 1」、反映で字下げ。
    let (_t, mut a) = notes("nv27e");
    ch(&mut a, 'o');
    assert_eq!(a.mode, Mode::Settings);
    for _ in 0..12 {
        if a.draft.as_ref().unwrap().sec == Sec::Tree {
            break;
        }
        press(&mut a, KeyCode::Tab);
    }
    let s = screen(&a);
    assert!(s.contains("親子"), "{s}");
    assert!(s.contains("○ オフ") && s.contains("▾ parent"), "{s}");
    a.draft.as_mut().unwrap().sel[Sec::Tree as usize] = 0;
    press(&mut a, KeyCode::Enter);
    assert!(screen(&a).contains("未反映 1"), "{}", screen(&a));
    let d = a.draft.as_mut().unwrap();
    d.sec = Sec::Buttons;
    d.sel[Sec::Buttons as usize] = 0;
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Table);
    assert_eq!(a.settings.tree.as_deref(), Some("parent"));
    assert!(
        names(&a).contains(&"└─▾ 画面 (1)".to_string()),
        "{:?}",
        names(&a)
    );
}

#[test]
fn test_nv_27_click_mark_folds() {
    // [utest -> req~navigation.parent-child-fold~3] 名前の欄の ▾ をクリック → 畳んで ▸。もう一度 → 開く。名前のほかの所のクリックは畳まない。
    let (_t, mut a) = notes("nv27f");
    tree_on(&mut a);
    let total = a.slots.len();
    let i = (0..a.slots.len())
        .find(|&i| matches!(a.slots[i], super::grid::Slot::Row(r) if a.src.label(&a.rows[r]).contains("設計")))
        .unwrap();
    let y = (super::view::data_y(&a) + i - a.top) as u16;
    let x = super::view::layout(&a).label_x() as u16;
    a.click(x, y);
    assert_eq!(a.slots.len(), total - 3);
    assert!(
        names(&a).contains(&"▸ 設計 (2)".to_string()),
        "{:?}",
        names(&a)
    );
    a.click(x + 1, y);
    assert_eq!(a.slots.len(), total);
    // 名前の文字のクリックは、畳まない(行を選ぶだけ)。
    a.row = 0;
    a.click(x + 3, y);
    assert_eq!(a.slots.len(), total);
}

#[test]
fn test_nv_27_count_direct_children() {
    // [utest -> req~navigation.parent-child-count~3] 子を持つ行の名前のあとに直の子の数: 設計は (2)(孫の部品は数えない)、画面は (1)。
    // 子の無い API と部品に数は無い。
    let (_t, mut a) = notes("nv27cnt1");
    tree_on(&mut a);
    let n = names(&a);
    assert!(n.contains(&"▾ 設計 (2)".to_string()), "{n:?}");
    assert!(n.contains(&"└─▾ 画面 (1)".to_string()), "{n:?}");
    assert!(n.contains(&"├── API".to_string()), "{n:?}");
    assert!(n.contains(&"  └── 部品".to_string()), "{n:?}");
}

#[test]
fn test_nv_27_count_stays_when_folded() {
    // [utest -> req~navigation.parent-child-count~3] 設計で Z → 子は隠れても `▸ 設計 (2)`。
    let (_t, mut a) = notes("nv27cnt2");
    tree_on(&mut a);
    a.refresh_if_needed();
    a.row = (0..a.slots.len())
        .find(|&i| matches!(a.slots[i], super::grid::Slot::Row(r) if a.src.label(&a.rows[r]).contains("設計")))
        .unwrap();
    ch(&mut a, 'Z');
    assert!(
        names(&a).contains(&"▸ 設計 (2)".to_string()),
        "{:?}",
        names(&a)
    );
}

#[test]
fn test_nv_27_count_only_rows_in_view() {
    // [utest -> req~navigation.parent-child-count~3] 子の API(done)を絞り込みで外す → `▾ 設計 (1)`(今のビューに並ぶ子だけを数える)。
    let (_t, mut a) = make(
        "nv27cnt3",
        &[
            ("設計.md", "---\nstatus: doing\n---\n"),
            ("画面.md", "---\nparent: \"[[設計]]\"\nstatus: todo\n---\n"),
            ("API.md", "---\nparent: \"[[設計]]\"\nstatus: done\n---\n"),
        ],
    );
    tree_on(&mut a);
    a.settings.filters = vec![Cond {
        col: "status".into(),
        op: Op::Drop(vec![Some("done".into())]),
    }];
    a.regrid = true;
    a.refresh_if_needed();
    let n = names(&a);
    assert!(n.contains(&"▾ 設計 (1)".to_string()), "{n:?}");
}

#[test]
fn test_nv_27_count_before_wbs_progress() {
    // [utest -> req~navigation.parent-child-count~3] WBS をオン → 数は名前のすぐあとで、進み具合の前(`▾ 1 設計 (2) · 割合%`)。
    let (_t, mut a) = notes("nv27cnt4");
    tree_on(&mut a);
    let v = |value: &str, percent: u8, label: &str| mdgrid::settings::WbsValue {
        value: value.into(),
        percent,
        label: label.into(),
    };
    a.settings.wbs = Some(mdgrid::settings::Wbs {
        key: "status".into(),
        map: vec![
            v("done", 100, "完了"),
            v("doing", 50, "作業中"),
            v("todo", 0, "未着手"),
        ],
    });
    a.regrid = true;
    a.refresh_if_needed();
    let n = names(&a);
    // 番号はメモ(1)の次の 2。
    assert!(n.iter().any(|x| x.starts_with("▾ 2 設計 (2) · ")), "{n:?}");
}

/// status でグループ分けする。
fn group_by_status(a: &mut App) {
    a.settings.group = mdgrid::settings::Group::By {
        col: "status".into(),
        dir: Dir::Asc,
        hide_empty: false,
    };
    a.regrid = true;
    a.refresh_if_needed();
}

/// 設計(doing)の下に画面と API(どちらも todo)。
fn across_groups(name: &str) -> (Tmp, App) {
    make(
        name,
        &[
            ("設計.md", "---\nstatus: doing\n---\n"),
            ("画面.md", "---\nparent: \"[[設計]]\"\nstatus: todo\n---\n"),
            ("API.md", "---\nparent: \"[[設計]]\"\nstatus: todo\n---\n"),
        ],
    )
}

/// 表の行(見出し・行・薄い行)ごとの、左の端の1桁と名前の欄(右の空白は除く)。見出しの上の空きは除く。
fn slot_lines(a: &App) -> Vec<(String, String)> {
    let lay = super::view::layout(a);
    let (x0, w) = (lay.label_x(), lay.label_w);
    let s = screen(a);
    let lines: Vec<&str> = s.lines().collect();
    let dy = super::view::data_y(a);
    (0..a.slots.len())
        // 見出しの上の空き(何も描かない選べない行)は除く。
        .filter(|&k| a.slots[k] != super::grid::Slot::Gap || !lines[dy + k].trim().is_empty())
        .map(|k| {
            let l = lines[dy + k];
            // まとまりの見出しは、印 `#` と行の全部の字(名前の欄の幅で切らない)。
            if matches!(a.slots[k], super::grid::Slot::Head(_)) {
                return ("#".to_string(), l.trim().to_string());
            }
            let mut col = 0;
            let (mut lead, mut name) = (String::new(), String::new());
            for c in l.chars() {
                let cw = super::width::width(&c.to_string());
                if col == 0 {
                    lead.push(c);
                } else if col >= x0 && col + cw <= x0 + w {
                    name.push(c);
                }
                col += cw;
            }
            // 今の行の `>` は、行の種類の印ではないので数えない。
            if lead == ">" {
                lead = " ".into();
            }
            (lead, name.trim_end().to_string())
        })
        .collect()
}

/// 名前が `name` の行を選んでいるか。
fn on(a: &App, name: &str) -> bool {
    a.cur_row()
        .is_some_and(|r| std::path::Path::new(&r.0).file_stem() == Some(name.as_ref()))
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// 親が別のまとまりにある子は、子のまとまりの中で、`^` の付いた薄い親の行(子の数つき)の下に、名前を親の名前より
/// 2桁右にして並ぶ。
/// 親のまとまりの「設計」はそのまま。
#[test]
fn test_away_parent_shown_as_context_row() {
    let (_t, mut a) = across_groups("nv27away1");
    tree_on(&mut a);
    group_by_status(&mut a);
    let got = slot_lines(&a);
    let names: Vec<(&str, &str)> = got.iter().map(|(l, n)| (l.trim(), n.as_str())).collect();
    // doing のまとまり(見出し・設計)、todo のまとまり(見出し・薄い設計・画面・API)。画面と API の順は名前の順。
    let todo_at = names
        .iter()
        .position(|(l, n)| *l == "#" && n.contains("todo"))
        .unwrap_or_else(|| panic!("{got:?}"));
    let doing: Vec<&(&str, &str)> = names[..todo_at].iter().filter(|(l, _)| *l != "#").collect();
    assert_eq!(doing, [&("", "    設計")], "{got:?}");
    let mut todo: Vec<(&str, &str)> = names[todo_at + 1..].to_vec();
    assert_eq!(todo[0], ("^", "  ▾ 設計 (2)"), "{got:?}");
    todo[1..].sort_unstable();
    assert_eq!(
        todo[1..],
        [("", "  └── 画面"), ("", "  ├── API")],
        "{got:?}"
    );
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// 薄い親の行は、まとまりの見出しの数に入らず、status などのセルは空。名前は薄い字。
#[test]
fn test_away_context_row_not_counted_and_blank() {
    let (_t, mut a) = across_groups("nv27away5");
    tree_on(&mut a);
    group_by_status(&mut a);
    let s = screen(&a);
    let head = s
        .lines()
        .find(|l| l.contains("todo") && l.contains('('))
        .unwrap_or_else(|| panic!("todo の見出しが無い:\n{s}"));
    // 見出しの数は2件(薄い「設計」を数えない)。
    assert!(head.contains("(2") && !head.contains("(3"), "{head}");
    let ghost = s
        .lines()
        .find(|l| l.starts_with('^'))
        .unwrap_or_else(|| panic!("{s}"));
    assert!(ghost.contains("設計"), "{ghost}");
    assert!(
        !ghost.contains("doing") && !ghost.contains("todo"),
        "{ghost}"
    );
    // 薄い字: 名前の桁の字に DIM が付く。
    let buf = super::test_screen::buffer(&a);
    let y = (0..buf.area.height)
        .find(|&y| buf[(0, y)].symbol() == "^")
        .unwrap();
    let lay = super::view::layout(&a);
    let x = (lay.label_x()..lay.label_x() + lay.label_w)
        .find(|&x| buf[(x as u16, y)].symbol() == "設")
        .unwrap_or_else(|| panic!("{ghost}"));
    assert!(
        buf[(x as u16, y)]
            .modifier
            .contains(ratatui::style::Modifier::DIM),
        "{ghost}"
    );
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// 見出しから j で薄い行を飛ばして画面を選び、k で薄い行を飛ばして見出しへ戻る。薄い行のクリックでは選びは変わらない。
#[test]
fn test_away_context_row_is_skipped_and_not_clickable() {
    let (_t, mut a) = across_groups("nv27away6");
    tree_on(&mut a);
    group_by_status(&mut a);
    let head = (0..a.slots.len())
        .rev()
        .find(|&k| matches!(a.slots[k], super::grid::Slot::Head(_)))
        .unwrap();
    a.row = head;
    ch(&mut a, 'j');
    let first = a.cur_row().expect("行を選んでいない");
    let first_name = std::path::Path::new(&first.0)
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        ["API", "画面"].contains(&first_name.as_str()),
        "{first_name}"
    );
    ch(&mut a, 'k');
    assert_eq!(a.row, head);
    ch(&mut a, 'j');
    let before = a.row;
    let k = (0..a.slots.len()).find(|&k| line_of_slot_is_ghost(&a, k));
    let k = k.expect("薄い行が無い");
    let y = (super::view::data_y(&a) + k) as u16;
    let lay = super::view::layout(&a);
    // 名前の字の上(まとまりの字下げ2桁と印2桁の右)。
    a.click(lay.label_x() as u16 + 5, y);
    assert_eq!(a.row, before);
    assert!(on(&a, &first_name));
}

fn line_of_slot_is_ghost(a: &App, k: usize) -> bool {
    let s = screen(a);
    let lines: Vec<&str> = s.lines().collect();
    lines[super::view::data_y(a) + k].starts_with('^')
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// 親と祖父が別のまとまりなら、薄い祖父・その下に薄い親・その下に子(名前の前は6桁)。
#[test]
fn test_away_context_rows_for_grandparents() {
    let (_t, mut a) = make(
        "nv27away7",
        &[
            ("計画.md", "---\nstatus: doing\n---\n"),
            ("設計.md", "---\nparent: \"[[計画]]\"\nstatus: doing\n---\n"),
            ("画面.md", "---\nparent: \"[[設計]]\"\nstatus: todo\n---\n"),
        ],
    );
    tree_on(&mut a);
    group_by_status(&mut a);
    let got = slot_lines(&a);
    let todo_at = got
        .iter()
        .position(|(l, n)| l == "#" && n.contains("todo"))
        .unwrap_or_else(|| panic!("{got:?}"));
    let todo: Vec<(&str, &str)> = got[todo_at + 1..]
        .iter()
        .map(|(l, n)| (l.trim(), n.as_str()))
        .collect();
    assert_eq!(
        todo,
        [
            ("^", "  ▾ 計画 (1)"),
            ("^", "  └─▾ 設計 (1)"),
            ("", "    └── 画面")
        ],
        "{got:?}"
    );
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// 薄い親の下の子の孫は、同じまとまりなら子の下にもう1段字下げ(薄い行は親だけ)。
#[test]
fn test_away_child_keeps_own_kids_indented() {
    let (_t, mut a) = make(
        "nv27away2",
        &[
            ("設計.md", "---\nstatus: doing\n---\n"),
            ("画面.md", "---\nparent: \"[[設計]]\"\nstatus: todo\n---\n"),
            ("部品.md", "---\nparent: \"[[画面]]\"\nstatus: todo\n---\n"),
        ],
    );
    tree_on(&mut a);
    group_by_status(&mut a);
    let got = slot_lines(&a);
    let todo_at = got
        .iter()
        .position(|(l, n)| l == "#" && n.contains("todo"))
        .unwrap_or_else(|| panic!("{got:?}"));
    let todo: Vec<(&str, &str)> = got[todo_at + 1..]
        .iter()
        .map(|(l, n)| (l.trim(), n.as_str()))
        .collect();
    assert_eq!(
        todo,
        [
            ("^", "  ▾ 設計 (1)"),
            ("", "  └─▾ 画面 (1)"),
            ("", "    └── 部品")
        ],
        "{got:?}"
    );
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// グループ分けをしなければ薄い行は無く、画面は設計の下で、名前を設計の名前より2桁右に。
#[test]
fn test_no_group_no_context_row() {
    let (_t, mut a) = across_groups("nv27away3");
    tree_on(&mut a);
    let got = slot_lines(&a);
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(
        got.iter().all(|(l, _)| l.trim() != "^" && l != "#"),
        "{got:?}"
    );
    assert!(got.iter().any(|(_, n)| n == "└── 画面"), "{got:?}");
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// 親を絞り込みで外すと、薄い行は無く、子は一番上の段。
#[test]
fn test_filtered_out_parent_no_context_row() {
    let (_t, mut a) = across_groups("nv27away4");
    tree_on(&mut a);
    a.settings.filters = vec![Cond {
        col: "status".into(),
        op: Op::Drop(vec![Some("doing".into())]),
    }];
    group_by_status(&mut a);
    let got = slot_lines(&a);
    let rows: Vec<(&str, &str)> = got
        .iter()
        .filter(|(l, _)| l != "#")
        .map(|(l, n)| (l.trim(), n.as_str()))
        .collect();
    let mut rows = rows;
    rows.sort_unstable();
    assert_eq!(rows, [("", "    API"), ("", "    画面")], "{got:?}");
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// ガントの画面には薄い行を出さず、画面と API は一番上の段と同じ形(▾ の2桁の空きだけ)で並ぶ。
#[test]
fn test_away_context_not_in_gantt() {
    let (_t, mut a) = make(
        "nv27away8",
        &[
            ("設計.md", "---\nstatus: doing\nstart: 2026-10-01\ndue: 2026-10-03\n---\n"),
            ("画面.md", "---\nparent: \"[[設計]]\"\nstatus: todo\nstart: 2026-10-02\ndue: 2026-10-04\n---\n"),
            ("API.md", "---\nparent: \"[[設計]]\"\nstatus: todo\nstart: 2026-10-02\ndue: 2026-10-05\n---\n"),
        ],
    );
    tree_on(&mut a);
    group_by_status(&mut a);
    ch(&mut a, 'C');
    assert_eq!(a.mode, Mode::Gantt, "{:?}", a.message);
    let s = screen(&a);
    for n in ["画面", "API"] {
        let l = s
            .lines()
            .find(|l| l.contains(n))
            .unwrap_or_else(|| panic!("{n}:\n{s}"));
        // 窓の枠 `│` のあと、選びの印か空白の1桁と、▾ の2桁の空きのすぐ後ろに名前(深さの字下げが無い)。
        let at = l.find(n).unwrap();
        let inner = l[..at].trim_start_matches('│');
        assert_eq!(inner.chars().count(), 3, "{n} は深さの字下げなし: {l:?}");
    }
    let g = a.gantt.as_ref().unwrap();
    assert_eq!(g.rows.len(), 3);
}

// [utest -> req~navigation.parent-child-away-mark~4]
/// ヘルプの印の一覧の「行の左」に `^` と、別のまとまりにある親を添えた行である旨。
#[test]
fn test_help_lists_context_row_mark() {
    let (_t, mut a) = across_groups("nv27away9");
    ch(&mut a, '?');
    let mut found = false;
    for _ in 0..40 {
        let s = screen(&a);
        if s.lines().any(|l| {
            l.trim_start().trim_start_matches("> ").starts_with("^ ") && l.contains("別のまとまり")
        }) {
            found = true;
            break;
        }
        press(&mut a, KeyCode::PageDown);
    }
    assert!(found, "ヘルプに ^ の印が無い:\n{}", screen(&a));
}

/// 設計(p2)の下に画面(p1)と API(p3)。3つとも todo で、同じまとまりに入る。
fn same_group(name: &str) -> (Tmp, App) {
    make(
        name,
        &[
            ("設計.md", "---\nstatus: todo\npriority: p2\n---\n"),
            (
                "画面.md",
                "---\nparent: \"[[設計]]\"\nstatus: todo\npriority: p1\n---\n",
            ),
            (
                "API.md",
                "---\nparent: \"[[設計]]\"\nstatus: todo\npriority: p3\n---\n",
            ),
            ("メモ.md", "---\nstatus: doing\npriority: p1\n---\n"),
        ],
    )
}

// [utest -> req~navigation.parent-child-groups~1]
/// グループ分けをしても、同じまとまりの子は、そのまとまりの中で親の下に字下げして並ぶ。
#[test]
fn test_same_group_children_under_parent() {
    let (_t, mut a) = same_group("nv27grp1");
    tree_on(&mut a);
    group_by_status(&mut a);
    let n = names(&a);
    let at = n
        .iter()
        .position(|x| x == "  ▾ 設計 (2)")
        .unwrap_or_else(|| panic!("{n:?}"));
    let mut kids = n[at + 1..at + 3].to_vec();
    kids.sort();
    assert_eq!(kids, vec!["  └── 画面", "  ├── API"], "{n:?}");
}

// [utest -> req~navigation.parent-child-groups~1]
/// まとまりの中で並べ替えても、子は親より上に出ず、並べ替えは兄弟の中で効く。
#[test]
fn test_same_group_sort_keeps_children_under_parent() {
    let (_t, mut a) = same_group("nv27grp2");
    a.settings.sorts = vec![("priority".into(), Dir::Asc)];
    tree_on(&mut a);
    group_by_status(&mut a);
    let n = names(&a);
    let at = n
        .iter()
        .position(|x| x == "  ▾ 設計 (2)")
        .unwrap_or_else(|| panic!("{n:?}"));
    assert_eq!(n[at + 1..at + 3], ["  ├── 画面", "  └── API"], "{n:?}");
}

#[test]
fn test_gantt_name_indent_same_as_table() {
    // [utest -> req~gantt.tree-wbs-order~2] ガントの名前の欄は表のノートの欄と同じ字下げと WBS の番号(重ねて足さない):
    // 部品(深さ2・子なし)は、選びの印の1桁のあとに6桁空けて `1.1.1 部品`。番号は1回だけ。
    let (_t, mut a) = make(
        "nv27gantt",
        &[
            ("設計.md", "---\nstatus: doing\nstart: 2026-10-01\ndue: 2026-10-05\n---\n"),
            ("画面.md", "---\nparent: \"[[設計]]\"\nstatus: todo\nstart: 2026-10-02\ndue: 2026-10-03\n---\n"),
            ("部品.md", "---\nparent: \"[[画面]]\"\nstatus: todo\nstart: 2026-10-02\ndue: 2026-10-02\n---\n"),
        ],
    );
    tree_on(&mut a);
    let v = |value: &str, percent: u8, label: &str| mdgrid::settings::WbsValue {
        value: value.into(),
        percent,
        label: label.into(),
    };
    a.settings.wbs = Some(mdgrid::settings::Wbs {
        key: "status".into(),
        map: vec![v("doing", 50, "作業中"), v("todo", 0, "未着手")],
    });
    a.regrid = true;
    a.refresh_if_needed();
    ch(&mut a, 'C');
    assert_eq!(a.mode, Mode::Gantt, "{:?}", a.message);
    let s = screen(&a);
    let l = s
        .lines()
        .find(|l| l.contains("部品"))
        .unwrap_or_else(|| panic!("{s}"));
    assert!(l.contains("│       1.1.1 部品"), "{l:?}");
    assert_eq!(l.matches("1.1.1").count(), 1, "{l:?}");
}

/// 画面の名前の欄から、todo のまとまりの見出しより下の(左の端, 名前)を返す。
fn todo_lines(a: &App) -> Vec<(String, String)> {
    let got = slot_lines(a);
    let at = got
        .iter()
        .position(|(l, n)| l == "#" && n.contains("todo"))
        .unwrap_or_else(|| panic!("{got:?}"));
    got[at + 1..]
        .iter()
        .map(|(l, n)| (l.trim().to_string(), n.clone()))
        .collect()
}

/// 薄い行の ▾/▸ の印の画面の位置。
fn ghost_mark_xy(a: &App) -> (u16, u16) {
    let k = (0..a.slots.len())
        .find(|&k| line_of_slot_is_ghost(a, k))
        .expect("薄い行が無い");
    let y = (super::view::data_y(a) + k) as u16;
    // まとまりの下の行は2桁字下げする(navigation.group-rows-indent)ので、印はその右。
    (super::view::layout(a).label_x() as u16 + 2, y)
}

/// 名前が `name` の行を選ぶ。
fn select(a: &mut App, name: &str) {
    let i = (0..a.slots.len())
        .find(|&i| {
            matches!(a.slots[i], super::grid::Slot::Row(r)
                if std::path::Path::new(&a.rows[r].0).file_stem() == Some(name.as_ref()))
        })
        .unwrap_or_else(|| panic!("{name} の行が無い"));
    a.row = i;
}

// [utest -> req~navigation.parent-child-away-fold~1]
/// 薄い親の行の ▾ をクリックすると、その下の子が隠れて ▸ になり、もう一度のクリックで戻る。
#[test]
fn test_away_click_mark_folds_and_unfolds() {
    let (_t, mut a) = across_groups("nv27awayfold1");
    tree_on(&mut a);
    group_by_status(&mut a);
    let (x, y) = ghost_mark_xy(&a);
    a.click(x, y);
    assert_eq!(
        todo_lines(&a),
        [("^".to_string(), "  ▸ 設計 (2)".to_string())]
    );
    let (x, y) = ghost_mark_xy(&a);
    a.click(x + 1, y);
    let mut todo = todo_lines(&a);
    assert_eq!(todo[0], ("^".to_string(), "  ▾ 設計 (2)".to_string()));
    todo[1..].sort_unstable();
    assert_eq!(
        todo[1..],
        [
            (String::new(), "  └── 画面".to_string()),
            (String::new(), "  ├── API".to_string())
        ]
    );
}

// [utest -> req~navigation.parent-child-away-fold~1]
/// 薄い親の下の「画面」で Z を押すと、薄い「設計」の下が畳まれ、選びは選べる行(todo の見出し)へ移る。
#[test]
fn test_away_shift_z_on_child_folds_the_context_parent() {
    let (_t, mut a) = across_groups("nv27awayfold2");
    tree_on(&mut a);
    group_by_status(&mut a);
    select(&mut a, "画面");
    ch(&mut a, 'Z');
    assert_eq!(
        todo_lines(&a),
        [("^".to_string(), "  ▸ 設計 (2)".to_string())]
    );
    let head = (0..a.slots.len())
        .rev()
        .find(|&k| matches!(a.slots[k], super::grid::Slot::Head(_)))
        .unwrap();
    assert_eq!(a.row, head);
}

// [utest -> req~navigation.parent-child-away-fold~1]
/// doing のまとまりの本物の「設計」で Z を押すと、todo のまとまりの薄い「設計」の下が畳まれ、もう一度で開く。選びは「設計」のまま。
#[test]
fn test_away_shift_z_on_the_real_parent_folds_and_unfolds() {
    let (_t, mut a) = across_groups("nv27awayfold3");
    tree_on(&mut a);
    group_by_status(&mut a);
    select(&mut a, "設計");
    ch(&mut a, 'Z');
    assert_eq!(
        todo_lines(&a),
        [("^".to_string(), "  ▸ 設計 (2)".to_string())]
    );
    assert!(on(&a, "設計"));
    ch(&mut a, 'Z');
    assert_eq!(todo_lines(&a).len(), 3);
    assert!(on(&a, "設計"));
}

// [utest -> req~navigation.parent-child-away-fold~1]
/// 薄い親の行の名前の字のクリックは、畳まない。
#[test]
fn test_away_click_on_the_name_does_not_fold() {
    let (_t, mut a) = across_groups("nv27awayfold4");
    tree_on(&mut a);
    group_by_status(&mut a);
    let (x, y) = ghost_mark_xy(&a);
    a.click(x + 3, y);
    assert_eq!(todo_lines(&a).len(), 3);
}

/// 画面の行 `line` の中の字 `needle` の桁(字の幅で数える)。
fn col_of(line: &str, needle: &str) -> usize {
    let at = line
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} が無い: {line}"));
    super::width::width(&line[..at])
}

/// 画面の行のうち `needle` のある最初の行。
fn line_of<'a>(s: &'a str, needle: &str) -> &'a str {
    s.lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle} の行が無い:\n{s}"))
}

// [utest -> req~navigation.group-rows-indent~1]
/// グループ分けをした表(親子はオフ)では、行の名前が見出しの ▾ より2桁右から始まる。
#[test]
fn test_group_rows_indent_plain() {
    let (_t, mut a) = make(
        "grpindent1",
        &[
            ("会議.md", "---\nstatus: todo\n---\n"),
            ("読書.md", "---\nstatus: todo\n---\n"),
        ],
    );
    group_by_status(&mut a);
    let s = screen(&a);
    let head = col_of(line_of(&s, "▾ status"), "▾");
    assert_eq!(col_of(line_of(&s, "会議"), "会議"), head + 2, "{s}");
    assert_eq!(col_of(line_of(&s, "読書"), "読書"), head + 2, "{s}");
}

// [utest -> req~navigation.group-rows-indent~1]
/// 親子をオンにすると、親の ▾ は見出しの ▾ より2桁右、子の名前は親の名前より2桁右。
#[test]
fn test_group_rows_indent_with_tree() {
    let (_t, mut a) = make(
        "grpindent2",
        &[
            ("設計.md", "---\nstatus: todo\n---\n"),
            ("画面.md", "---\nparent: \"[[設計]]\"\nstatus: todo\n---\n"),
        ],
    );
    tree_on(&mut a);
    group_by_status(&mut a);
    let s = screen(&a);
    let head = col_of(line_of(&s, "▾ status"), "▾");
    let parent = line_of(&s, "設計");
    assert_eq!(col_of(parent, "▾"), head + 2, "{s}");
    assert_eq!(
        col_of(line_of(&s, "画面"), "画面"),
        col_of(parent, "設計") + 2,
        "{s}"
    );
}

// [utest -> req~navigation.group-rows-indent~1]
/// グループ分けをしていない表では、字下げは足されない。
#[test]
fn test_group_rows_indent_off_without_groups() {
    let (_t, mut a) = make(
        "grpindent3",
        &[
            ("設計.md", "---\nstatus: todo\n---\n"),
            ("画面.md", "---\nparent: \"[[設計]]\"\nstatus: todo\n---\n"),
        ],
    );
    tree_on(&mut a);
    assert_eq!(names(&a), ["▾ 設計 (1)", "└── 画面"]);
}

// ---- navigation.parent-child-lines: 木の線 ----

fn configured(name: &str, config: &str) -> (Tmp, App) {
    let (t, mut a) = notes(name);
    a.configure(&mdgrid::config::parse(config).unwrap().0);
    tree_on(&mut a);
    (t, a)
}

// [utest -> req~navigation.parent-child-lines~2]
/// 既定で、下に兄弟が続く行は `├─`、最後の兄弟は `└─`、子の無い行は ▾ の所に `─`。一番上の段に線は無い。
#[test]
fn test_tree_lines_default_on() {
    let (_t, a) = configured("treelines1", "");
    assert_eq!(
        names(&a),
        [
            "  メモ",
            "▾ 設計 (2)",
            "├── API",
            "└─▾ 画面 (1)",
            "  └── 部品"
        ]
    );
}

// [utest -> req~navigation.parent-child-lines~2]
/// 上の段の行に下の兄弟が続くあいだは、その段に `│` が通る。
#[test]
fn test_tree_lines_pipe_while_upper_sibling_follows() {
    let (_t, mut a) = configured("treelines2", "");
    // n の順で 画面(1)・API(2)。
    a.settings.sorts = vec![("n".into(), Dir::Asc)];
    a.regrid = true;
    a.refresh_if_needed();
    let n = names(&a);
    let at = n
        .iter()
        .position(|x| x == "├─▾ 画面 (1)")
        .unwrap_or_else(|| panic!("{n:?}"));
    assert_eq!(n[at + 1..at + 3], ["│ └── 部品", "└── API"], "{n:?}");
}

// [utest -> req~navigation.parent-child-lines~2]
/// `tree_lines = false` なら線は無く、名前の始まる桁は線のあるときと同じ。
#[test]
fn test_tree_lines_off_keeps_columns() {
    let (_t, on) = configured("treelines3a", "");
    let (_t2, off) = configured("treelines3b", "[display]\ntree_lines = false\n");
    assert_eq!(
        names(&off),
        [
            "  メモ",
            "▾ 設計 (2)",
            "    API",
            "  ▾ 画面 (1)",
            "      部品"
        ]
    );
    let lines = ['├', '└', '│', '─'];
    let blank: Vec<String> = names(&on)
        .iter()
        .map(|n| {
            n.chars()
                .map(|c| if lines.contains(&c) { ' ' } else { c })
                .collect()
        })
        .collect();
    assert_eq!(blank, names(&off));
}

// [utest -> req~navigation.parent-child-lines~2]
/// 幅があいまいな字を全角として数える設定では、線は ASCII の字で、名前の桁は変わらない。
#[test]
fn test_tree_lines_ascii_with_ambiguous_wide() {
    let (_t, a) = configured("treelines4", "[terminal]\nambiguous_wide = true\n");
    let s = screen(&a);
    for (lead, name) in [("|-- ", "API"), ("`-", "画面"), ("`-- ", "部品")] {
        let l = s
            .lines()
            .find(|l| l.contains(name))
            .unwrap_or_else(|| panic!("{name}:\n{s}"));
        assert!(l.contains(lead), "{name}: {l}\n{s}");
    }
    for c in ['├', '└', '│', '─'] {
        let table: String = s
            .lines()
            .filter(|l| l.contains("todo") || l.contains("done"))
            .collect();
        assert!(!table.contains(c), "{c}:\n{s}");
    }
}

// [utest -> req~navigation.parent-child-lines~2]
/// ガントの画面の名前の欄には線を引かない。
#[test]
fn test_tree_lines_not_in_gantt() {
    let (_t, mut a) = make(
        "treelines5",
        &[
            ("設計.md", "---\nstart: 2026-10-01\ndue: 2026-10-09\n---\n"),
            (
                "画面.md",
                "---\nparent: \"[[設計]]\"\nstart: 2026-10-02\ndue: 2026-10-05\n---\n",
            ),
        ],
    );
    tree_on(&mut a);
    assert_eq!(names_plain(&a), ["▾ 設計 (1)", "└── 画面"]);
    ch(&mut a, 'C');
    assert_eq!(a.mode, Mode::Gantt, "{:?}", a.message);
    let s = screen(&a);
    let l = s
        .lines()
        .find(|l| l.contains("画面"))
        .unwrap_or_else(|| panic!("{s}"));
    let before = &l[..l.find("画面").unwrap()];
    assert!(!before.contains('└') && !before.contains('─'), "{l}");
}

/// `names` と同じ(行を status の値で選ばない。どの行も)。
fn names_plain(a: &App) -> Vec<String> {
    slot_lines(a).into_iter().map(|(_, n)| n).collect()
}

// [utest -> req~navigation.parent-child-lines~2]
/// ビューの設定の「表示」の区画で「親子の線」をオフにして反映すると、線が消える。
#[test]
fn test_tree_lines_off_from_settings_screen() {
    let (_t, mut a) = configured("treelines6", "");
    assert!(names(&a).contains(&"├── API".to_string()));
    ch(&mut a, 'o');
    assert_eq!(a.mode, Mode::Settings);
    assert!(!super::test_display_options::toggle_display(
        &mut a,
        "親子の線"
    ));
    super::test_settings_screen::apply_btn(&mut a);
    assert!(
        names(&a).contains(&"    API".to_string()),
        "{:?}",
        names(&a)
    );
}

// [utest -> req~navigation.parent-child-lines~2]
/// 高さが2行の行では、2行目の名前の欄にも線が続く: 下に兄弟が続く段と、開いている親の ▾ の下に `│`。
#[test]
fn test_tree_lines_continue_on_tall_rows() {
    let long = "あ".repeat(60);
    let memo = format!("memo: {long}\n");
    let (_t, mut a) = make(
        "treelines7",
        &[
            ("設計.md", &format!("---\nstatus: doing\n{memo}---\n")),
            (
                "画面.md",
                &format!("---\nparent: \"[[設計]]\"\nstatus: todo\n{memo}---\n"),
            ),
            (
                "API.md",
                &format!("---\nparent: \"[[設計]]\"\nstatus: todo\n{memo}---\n"),
            ),
            (
                "部品.md",
                &format!("---\nparent: \"[[画面]]\"\nstatus: done\n{memo}---\n"),
            ),
        ],
    );
    a.configure(
        &mdgrid::config::parse("[display]\nrow_extra_lines = 1\n")
            .unwrap()
            .0,
    );
    tree_on(&mut a);
    let lay = super::view::layout(&a);
    let (x0, w) = (lay.label_x(), lay.label_w);
    let s = screen(&a);
    let got: Vec<String> = s
        .lines()
        .skip(super::view::data_y(&a))
        .take(8)
        .map(|l| {
            let mut col = 0;
            let mut out = String::new();
            for c in l.chars() {
                let cw = super::width::width(&c.to_string());
                if col >= x0 && col + cw <= x0 + w {
                    out.push(c);
                }
                col += cw;
            }
            out.trim_end().to_string()
        })
        .collect();
    assert_eq!(
        got,
        [
            "▾ 設計 (2)",
            "│",
            "├── API",
            "│",
            "└─▾ 画面 (1)",
            "  │",
            "  └── 部品",
            "",
        ],
        "{s}"
    );
}

// [utest -> req~navigation.parent-child-fold~3]
/// ノートの欄を狭めて ▾ が欄に入らないとき、▾ があるはずの桁(値のセルの上)をクリックしても畳まない。
#[test]
fn test_fold_mark_outside_narrow_name_column_does_not_fold() {
    let (_t, mut a) = configured("foldnarrow", "");
    a.set_note_width(1);
    let at = a
        .slots
        .iter()
        .position(
            |s| matches!(s, super::grid::Slot::Row(r) if a.src.label(&a.rows[*r]).contains("画面")),
        )
        .unwrap();
    let lay = super::view::layout(&a);
    let y = (super::view::data_y(&a) + at) as u16;
    // 深さ1の ▾ は、欄の頭から2桁目と3桁目。
    for dx in 2..4 {
        a.click((lay.label_x() + dx) as u16, y);
    }
    assert!(a.tree_folded.is_empty(), "値のセルのクリックで畳んだ");
}

// [utest -> req~screen.click-name~3]
/// 選んだ子の行の、親子の線の上をクリックしてもエディタは開かない。名前の字の上なら開く。
#[test]
fn test_click_on_tree_lines_does_not_open_editor() {
    let (_t, mut a) = configured("clicklines", "");
    let at = a
        .slots
        .iter()
        .position(
            |s| matches!(s, super::grid::Slot::Row(r) if a.src.label(&a.rows[*r]).contains("API")),
        )
        .unwrap();
    let lay = super::view::layout(&a);
    let y = (super::view::data_y(&a) + at) as u16;
    // `├── API`: 線は欄の頭の4桁、名前はその右。
    let x0 = lay.label_x() as u16;
    a.click(x0, y);
    assert_eq!(a.row, at);
    a.click(x0 + 1, y);
    assert!(!a.wants_editor(), "親子の線の上のクリックで開いた");
    assert_eq!(a.mode, Mode::Table);
    a.click(x0 + 4, y);
    assert!(a.wants_editor(), "名前の字の上のクリックで開かない");
}

// [utest -> req~navigation.fold-all~1]
/// まとまりのある表で `_`: 全部畳んで見出しだけになり、選ぶ所は選んでいた行のまとまりの見出し。もう一度で全部開く。
#[test]
fn test_fold_all_groups_and_back() {
    let (_t, mut a) = notes("foldall1");
    group_by_status(&mut a);
    let groups = a.groups.len();
    assert!(groups >= 2);
    let before = a.slots.clone();
    // 2つ目のまとまりの最初の行を選ぶ。
    let head1 = a
        .slots
        .iter()
        .position(|s| *s == super::grid::Slot::Head(1))
        .unwrap();
    a.row = head1 + 1;
    ch(&mut a, '_');
    assert_eq!(a.slots.len(), groups, "{:?}", a.slots);
    assert!(a
        .slots
        .iter()
        .all(|s| matches!(s, super::grid::Slot::Head(_))));
    assert_eq!(a.slots[a.row], super::grid::Slot::Head(1));
    ch(&mut a, '_');
    assert_eq!(a.slots, before);
    assert!(a.folded.is_empty());
}

// [utest -> req~navigation.fold-all~1]
/// まとまりの無い表で `_`: 子のある行を全部畳み、選ぶ所は一番上の祖先。
#[test]
fn test_fold_all_parents_moves_to_top_ancestor() {
    let (_t, mut a) = notes("foldall2");
    tree_on(&mut a);
    let at = (0..a.slots.len())
        .find(|&i| row_at(&a, i).is_some_and(|r| a.src.label(&r).contains("部品")))
        .unwrap();
    a.row = at;
    ch(&mut a, '_');
    let shown: Vec<String> = (0..a.slots.len())
        .filter_map(|i| row_at(&a, i))
        .map(|r| a.src.label(&r))
        .collect();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(a.src.label(&a.cur_row().unwrap()).contains("設計"));
}

// [utest -> req~navigation.fold-all~1]
/// まとまりを1つだけ畳んだ表で `_`: 全部開く。
#[test]
fn test_fold_all_unfolds_when_anything_is_folded() {
    let (_t, mut a) = notes("foldall3");
    group_by_status(&mut a);
    let before = a.slots.clone();
    a.toggle_group(0);
    assert_ne!(a.slots, before);
    ch(&mut a, '_');
    assert_eq!(a.slots, before);
}

// [utest -> req~navigation.fold-all~1]
/// グループ分けも親子も無い表で `_`: 何も変わらず、畳むものが無いと言う。
#[test]
fn test_fold_all_nothing_to_fold() {
    let (_t, mut a) = notes("foldall4");
    let before = a.slots.clone();
    ch(&mut a, '_');
    assert_eq!(a.slots, before);
    assert!(a.message.is_some());
    assert!(a.folded.is_empty() && a.tree_folded.is_empty());
}

/// slot `i` のノートの行(見出しと空きは None)。
fn row_at(a: &App, i: usize) -> Option<mdgrid::source::RowId> {
    match a.slots.get(i) {
        Some(super::grid::Slot::Row(r)) => a.rows.get(*r).cloned(),
        _ => None,
    }
}
