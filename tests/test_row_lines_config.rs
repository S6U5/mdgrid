//! 表の行を伸ばす設定 `display.row_extra_lines`(CV-8)の読み込みと書き出し(SR-21)の受け入れ試験。
//! 0〜9 の整数。既定 0。範囲の外・整数でない値は警告して既定。`--print-config` の `[display]` は19項目(2026-12-04 に header_lines と tree_lines、2026-12-03 に row_wrap が増えた。2026-10-15-note-path で note_path、2026-10-15-note-name で note_name、2026-10-15-tab-wrap で tab_wrap、2026-10-15-tab-wrap-below で tab_wrap_gap が増えた)。
//! 記録: specs/_history/decidespec/_changes/2026-10-12-row-lines.md(タスク #1)。環境変数は書き換えない(子の環境だけ)。

use mdgrid::config::parse;
use std::process::Command;

/// 決まった表示の設定の字(項目を名前で読む。型の形に頼らない)。
fn display_debug(text: &str) -> (String, Vec<String>) {
    let (c, warnings) = parse(text).expect("読める");
    (format!("{:?}", c.resolved().display), warnings)
}

#[test]
fn test_cv_8_config_default_is_zero() {
    // [stest -> req~cell-view.row-lines-extend~1, req~cell-view.row-lines-zero~1, req~cell-view.row-lines-settings-toggle~1, req~cell-view.row-lines-view-override~1, req~cell-view.row-lines-out-of-range~1] 書かなければ 0。
    let (d, w) = display_debug("");
    assert!(w.is_empty(), "{w:?}");
    assert!(d.contains("row_extra_lines: 0"), "{d}");
}

#[test]
fn test_cv_8_config_reads_value() {
    // [stest -> req~cell-view.row-lines-extend~1, req~screen.display-config-keys~5] `[display] row_extra_lines = 2` → 2(警告なし)。上限の 9 も読める。
    for n in [2, 9] {
        let (d, w) = display_debug(&format!("[display]\nrow_extra_lines = {n}\n"));
        assert!(w.is_empty(), "{n}: {w:?}");
        assert!(d.contains(&format!("row_extra_lines: {n}")), "{d}");
    }
}

#[test]
fn test_cv_8_config_out_of_range_warns() {
    // [stest -> req~cell-view.row-lines-out-of-range~1] `row_extra_lines = 12`・`-1`・`1.5`・`"two"` → 警告して既定の 0。
    for v in ["12", "-1", "1.5", "\"two\""] {
        let (d, w) = display_debug(&format!("[display]\nrow_extra_lines = {v}\n"));
        assert_eq!(w.len(), 1, "{v}: {w:?}");
        assert!(w[0].contains("display.row_extra_lines"), "{v}: {w:?}");
        assert!(d.contains("row_extra_lines: 0"), "{v}: {d}");
    }
}

#[test]
fn test_row_wrap_config_reads_list() {
    // [stest -> req~cell-view.row-lines-columns~1] `row_wrap = ["file.name", "desc"]` を読み、書かない・空の並びは「全部の列」。
    let (c, w) = parse("[display]\nrow_wrap = [\"file.name\", \"desc\"]\n").expect("読める");
    assert!(w.is_empty(), "{w:?}");
    let wrap = c.resolved().display.row_wrap.expect("並びを持つ");
    assert_eq!(wrap.cols(), ["file.name", "desc"]);
    assert!(wrap.has("desc") && wrap.has("note.desc") && !wrap.has("url"));
    for text in ["", "[display]\nrow_wrap = []\n"] {
        let (c, w) = parse(text).expect("読める");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(c.resolved().display.row_wrap, None, "{text}");
    }
}

#[test]
fn test_row_wrap_config_bad_value_warns() {
    // [stest -> req~cell-view.row-lines-columns~1] 文字列の並びでない値は、display.row_wrap の警告が1つ出て使わない。
    for v in ["\"desc\"", "3", "[1, 2]"] {
        let (c, w) = parse(&format!("[display]\nrow_wrap = {v}\n")).expect("読める");
        assert_eq!(w.len(), 1, "{v}: {w:?}");
        assert!(w[0].contains("display.row_wrap"), "{v}: {w:?}");
        assert_eq!(c.resolved().display.row_wrap, None, "{v}");
    }
}

#[test]
fn test_cv_8_config_view_override_is_known() {
    // [stest -> req~cell-view.row-lines-view-override~1] ビューごとの上書き(SR-20)の項目として知られている。
    assert!(
        mdgrid::display::OVERRIDE_KEYS.contains(&"row_extra_lines"),
        "{:?}",
        mdgrid::display::OVERRIDE_KEYS
    );
}

#[test]
fn test_sr_21_row_extra_lines_in_print_config() {
    // [stest -> req~screen.display-config-keys~5, req~cell-view.row-lines-view-override~1] --print-config の [display] に row_extra_lines = 0 が出て、項目は18。
    let nowhere =
        std::env::temp_dir().join(format!("mdgrid-row-lines-none-{}", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_mdgrid"))
        .arg("--print-config")
        .env("XDG_CONFIG_HOME", &nowhere)
        .env("XDG_STATE_HOME", &nowhere)
        .output()
        .expect("mdgrid を起動できる");
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).unwrap();
    let table: toml::Table = text.parse().expect("TOML");
    let display = table["display"].as_table().expect("[display]");
    assert_eq!(
        display
            .get("row_extra_lines")
            .and_then(toml::Value::as_integer),
        Some(0),
        "{text}"
    );
    assert_eq!(display.len(), 19, "{display:?}");
}
