//! 列ごとの幅の既定 `display.column_width`(cell-view.column-width-config)の読み込みと書き出しの試験。
//! 環境変数は書き換えない(子の環境だけ)。

use mdgrid::config::parse;
use std::process::Command;

#[test]
fn test_column_width_config_reads() {
    // [stest -> req~cell-view.column-width-config~1] 書かなければ無し。`column_width = { description = 50 }` で description が 50(警告なし)。ビューごとの上書きの項目でもある。
    let (c, w) = parse("").expect("読める");
    assert!(w.is_empty(), "{w:?}");
    assert!(c.resolved().display.column_width.is_none());
    let (c, w) = parse("[display]\ncolumn_width = { description = 50, \"file.name\" = 24 }\n")
        .expect("読める");
    assert!(w.is_empty(), "{w:?}");
    let cw = c.resolved().display.column_width.expect("幅の表");
    assert_eq!(cw.get("description"), Some(50));
    assert_eq!(cw.get("file.name"), Some(24));
    assert_eq!(cw.get("status"), None);
    assert!(mdgrid::display::OVERRIDE_KEYS.contains(&"column_width"));
}

#[test]
fn test_column_width_config_bad_values_warn() {
    // [stest -> req~cell-view.column-width-config~1] 1 以上の整数でない幅は、その列を言う警告を出して使わない(ほかの列は使う)。表でない値も警告。
    let (c, w) =
        parse("[display]\ncolumn_width = { description = 0, url = 20 }\n").expect("読める");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("display.column_width.description"), "{w:?}");
    let cw = c.resolved().display.column_width.expect("幅の表");
    assert_eq!(cw.get("description"), None);
    assert_eq!(cw.get("url"), Some(20));
    let (c, w) = parse("[display]\ncolumn_width = 50\n").expect("読める");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("display.column_width"), "{w:?}");
    assert!(c.resolved().display.column_width.is_none());
}

#[test]
fn test_column_width_in_print_config() {
    // [stest -> req~cell-view.column-width-config~1, req~screen.display-config-keys~5] --print-config の [display] に column_width = {} が出る。
    let nowhere =
        std::env::temp_dir().join(format!("mdgrid-column-width-none-{}", std::process::id()));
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
    assert!(
        display
            .get("column_width")
            .and_then(toml::Value::as_table)
            .is_some_and(toml::Table::is_empty),
        "{text}"
    );
}

#[test]
fn test_column_width_config_merges_per_column() {
    // [stest -> req~cell-view.column-width-config~1] 狭い範囲に書いた列だけが変わり、広い範囲に書いたほかの列の幅は残る。
    let (c, _) =
        parse("[display]\ncolumn_width = { description = 50, url = 20 }\n").expect("読める");
    let base = c.resolved().display;
    let over = mdgrid::display::DisplayOverride {
        column_width: mdgrid::display::ColumnWidth::new(&[("url".to_string(), 30)]),
        ..Default::default()
    };
    let cw = over.over(&base).column_width.expect("幅の表");
    assert_eq!(cw.get("description"), Some(50));
    assert_eq!(cw.get("url"), Some(30));
}
