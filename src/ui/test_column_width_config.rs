//! 列ごとの幅の既定 `display.column_width`(cell-view.column-width-config)の試験。

use super::test_screen::{app_of, Tmp};
use super::*;
use mdgrid::config::parse;

fn open(name: &str, config: &str, desc: &str, cols: u16) -> (Tmp, App, Vec<String>) {
    let tmp = Tmp::new(name);
    tmp.write(
        "a.md",
        &format!("---\nstatus: todo\ndescription: {desc}\n---\n"),
    );
    tmp.write("b.md", "---\nstatus: done\ndescription: x\n---\n");
    let mut a = app_of(&tmp, ColorMode::None);
    let (c, warnings) = parse(config).unwrap();
    a.configure(&c);
    a.resize(cols, 24);
    a.refresh();
    (tmp, a, warnings)
}

fn width_of(a: &App, col: &str) -> usize {
    let i = a.cols.iter().position(|c| c == col).expect("列がある");
    view::layout(a).widths[i]
}

const CFG: &str = "[display]\ncolumn_width = { description = 50 }\n";

#[test]
fn test_column_width_config_wider_than_cap() {
    // [utest -> req~cell-view.column-width-config~1] 幅 120 の端末で description = 50、80 字の値 → 列の幅は 50 桁(画面の3割では切らない)。
    let long = "d".repeat(80);
    let (_t, a, w) = open("cwc1", CFG, &long, 120);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(width_of(&a, "description"), 50);
    // 設定の無いときは画面の3割までで、50 より狭い。
    let (_t2, plain, _) = open("cwc1p", "", &long, 120);
    assert!(width_of(&plain, "description") < 50);
}

#[test]
fn test_column_width_config_keeps_width_for_short_values() {
    // [utest -> req~cell-view.column-width-config~1] 値がどれも短くても、列の幅は 50 桁のまま(値の幅に縮めない)。
    let (_t, a, _) = open("cwc2", CFG, "short", 120);
    assert_eq!(width_of(&a, "description"), 50);
}

#[test]
fn test_column_width_config_manual_width_wins() {
    // [utest -> req~cell-view.column-width-config~1] 見出しの右の境界を左へ 10 桁ドラッグすると 40 桁(手で決めた幅が設定より先)。
    let (_t, mut a, _) = open("cwc3", CFG, "short", 120);
    let i = a.cols.iter().position(|c| c == "description").unwrap();
    let hy = view::data_y(&a) as u16 - 1;
    let x = (0..120u16)
        .find(|&x| view::boundary_at(&a, x, hy).is_some_and(|d| d.col == i))
        .expect("description の右の境界");
    a.click(x, hy);
    a.drag(x - 10);
    a.release();
    assert_eq!(width_of(&a, "description"), 40);
}

#[test]
fn test_column_width_config_fits_narrow_screen() {
    // [utest -> req~cell-view.column-width-config~1] 幅 40 の端末では、値の列に使える幅までに収まる。
    let (_t, a, _) = open("cwc4", CFG, "short", 40);
    let w = width_of(&a, "description");
    assert!((1..40).contains(&w), "{w}");
    assert!(w <= view::max_column_width(&a), "{w}");
}

#[test]
fn test_column_width_config_note_field() {
    // [utest -> req~cell-view.column-width-config~1] "file.name" = 24 → ノートの欄の幅が 24 桁。
    let (_t, a, w) = open(
        "cwc5",
        "[display]\ncolumn_width = { \"file.name\" = 24 }\n",
        "short",
        120,
    );
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(view::layout(&a).label_w, 24);
}

#[test]
fn test_column_width_config_bad_width_warns() {
    // [utest -> req~cell-view.column-width-config~1] 0 や文字列の幅は display.column_width.description を言う警告を出し、その列は設定の無いときの幅。
    let (_t0, plain, _) = open("cwc6p", "", "short", 120);
    for bad in ["0", "\"wide\""] {
        let cfg = format!("[display]\ncolumn_width = {{ description = {bad} }}\n");
        let (_t, a, w) = open("cwc6", &cfg, "short", 120);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("display.column_width.description"), "{w:?}");
        assert_eq!(width_of(&a, "description"), width_of(&plain, "description"));
    }
}

#[test]
fn test_column_width_config_unknown_column_ignored() {
    // [utest -> req~cell-view.column-width-config~1] 表に無い列を書いても、何も変わらず警告も出ない。
    let (_t0, plain, _) = open("cwc7p", "", "short", 120);
    let (_t, a, w) = open(
        "cwc7",
        "[display]\ncolumn_width = { nothing = 30 }\n",
        "short",
        120,
    );
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(view::layout(&a).widths, view::layout(&plain).widths);
    assert_eq!(view::layout(&a).label_w, view::layout(&plain).label_w);
}

fn press(a: &mut App, keys: &str) {
    for c in keys.chars() {
        super::test_screen::ch(a, c);
    }
}

#[test]
fn test_note_column_key_widens() {
    // [utest -> req~screen.note-column-key-width~1] `}` を3回押すと、ノートの欄の幅が3桁広がる。
    let (_t, mut a, _) = open("nkw1", "", "short", 80);
    let w0 = view::layout(&a).label_w;
    press(&mut a, "}}}");
    assert_eq!(view::layout(&a).label_w, w0 + 3);
}

#[test]
fn test_note_column_key_narrow_stops_at_one() {
    // [utest -> req~screen.note-column-key-width~1] `{` を欄の幅より多い回数押すと、幅は1桁で止まる。
    let (_t, mut a, _) = open("nkw2", "", "short", 80);
    let w0 = view::layout(&a).label_w;
    press(&mut a, &"{".repeat(w0 + 3));
    assert_eq!(view::layout(&a).label_w, 1);
}

#[test]
fn test_note_column_key_ignored_without_names() {
    // [utest -> req~screen.note-column-key-width~1] 名前を出さない表(note_path = "off")では `{` `}` を押しても何も変わらない。
    let (_t, mut a, _) = open("nkw3", "[display]\nnote_path = \"off\"\n", "short", 80);
    let before = view::layout(&a);
    press(&mut a, "}}{");
    let after = view::layout(&a);
    assert_eq!(after.label_w, before.label_w);
    assert_eq!(after.widths, before.widths);
    assert!(a.widths.is_empty());
}

#[test]
fn test_auto_width_resets_manual_widths() {
    // [utest -> req~screen.auto-width~1] `>` と `}` で広げたあと `=` を押すと、値の列もノートの欄も手で変える前の幅に戻る。
    let (_t, mut a, _) = open("aw1", "", "short", 80);
    let before = view::layout(&a);
    press(&mut a, ">>}}");
    let wide = view::layout(&a);
    assert_eq!(wide.label_w, before.label_w + 2);
    assert_eq!(wide.widths[a.col], before.widths[a.col] + 2);
    press(&mut a, "=");
    let after = view::layout(&a);
    assert_eq!(after.label_w, before.label_w);
    assert_eq!(after.widths, before.widths);
}

#[test]
fn test_auto_width_goes_back_to_config_width() {
    // [utest -> req~screen.auto-width~1] column_width = { description = 50 } の表で `<` で狭めたあと `=` を押すと、50 桁に戻る。
    let (_t, mut a, _) = open("aw2", CFG, "short", 120);
    a.col = a.cols.iter().position(|c| c == "description").unwrap();
    press(&mut a, "<<<");
    assert_eq!(width_of(&a, "description"), 47);
    press(&mut a, "=");
    assert_eq!(width_of(&a, "description"), 50);
}
