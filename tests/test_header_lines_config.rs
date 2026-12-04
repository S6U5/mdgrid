//! 列の見出しの行だけの区切り線の設定 `display.header_lines`(screen.header-lines)の読み込みと書き出しの試験。
//! 環境変数は書き換えない(子の環境だけ)。

use mdgrid::config::parse;
use std::process::Command;

#[test]
fn test_header_lines_config_reads_and_defaults() {
    // [stest -> req~screen.header-lines~1] 書かなければ false、`header_lines = true` で true(警告なし)。ビューごとの上書きの項目でもある。
    let (c, w) = parse("").expect("読める");
    assert!(w.is_empty(), "{w:?}");
    assert!(!c.resolved().display.header_lines);
    let (c, w) = parse("[display]\nheader_lines = true\n").expect("読める");
    assert!(w.is_empty(), "{w:?}");
    assert!(c.resolved().display.header_lines);
    assert!(mdgrid::display::OVERRIDE_KEYS.contains(&"header_lines"));
}

#[test]
fn test_header_lines_config_bad_value_warns() {
    // [stest -> req~screen.header-lines~1] `header_lines = "yes"` は display.header_lines を言う警告を出し、既定(false)。
    let (c, w) = parse("[display]\nheader_lines = \"yes\"\n").expect("読める");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("display.header_lines"), "{w:?}");
    assert!(!c.resolved().display.header_lines);
}

#[test]
fn test_header_lines_in_print_config() {
    // [stest -> req~screen.header-lines~1, req~screen.display-config-keys~5] --print-config の [display] に header_lines = false が出る。
    let nowhere =
        std::env::temp_dir().join(format!("mdgrid-header-lines-none-{}", std::process::id()));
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
        display.get("header_lines").and_then(toml::Value::as_bool),
        Some(false),
        "{text}"
    );
}
