//! ビューの設定の読み方(screen.view-settings-lenient): views.toml のビューの設定の display・look・dates・edit に
//! 誤った項目があっても、その項目だけ警告して無視し、ビューは残す。環境変数は書き換えない。

use std::path::PathBuf;

/// 設定のフォルダ(views.toml を置く)とノートのフォルダを作る。`settings` はビューの設定の下に書く TOML。
fn views_toml(name: &str, settings: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("mdgrid-lenient-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (conf, notes) = (root.join("conf"), root.join("notes"));
    std::fs::create_dir_all(&conf).unwrap();
    std::fs::create_dir_all(&notes).unwrap();
    let p = toml::Value::String(
        std::fs::canonicalize(&notes)
            .unwrap()
            .to_string_lossy()
            .into_owned(),
    );
    let text = format!("[[table]]\npath = {p}\n[[table.view]]\nname = \"w\"\n{settings}\n");
    std::fs::write(conf.join("views.toml"), text).unwrap();
    (conf, notes)
}

fn clean(conf: &std::path::Path) {
    let _ = std::fs::remove_dir_all(conf.parent().unwrap());
}

#[test]
fn test_bad_display_value_warns_and_keeps_the_view() {
    // [utest -> req~screen.view-settings-lenient~1] display の zebra が真偽でない → 警告1つ(項目の名前つき)。ビューは残り、同じ表のほかの項目(header_lines)は効く。
    let (conf, notes) = views_toml(
        "display",
        "[table.view.settings.display]\nzebra = \"yes\"\nheader_lines = true",
    );
    let (views, warns) = mdgrid::views::load_views(&conf, &notes);
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert!(
        warns[0].contains("table.view.settings.display.zebra"),
        "{warns:?}"
    );
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].name, "w");
    assert_eq!(views[0].settings.display.zebra, None);
    assert_eq!(views[0].settings.display.header_lines, Some(true));
    clean(&conf);
}

#[test]
fn test_each_bad_display_value_gets_its_own_warning() {
    // [utest -> req~screen.view-settings-lenient~1] 誤りが2つ(tabs の知らない名前・bar_padding の範囲の外)→ 警告2つ。ビューは残る。
    let (conf, notes) = views_toml(
        "display2",
        "[table.view.settings.display]\ntabs = \"bogus\"\nbar_padding = 99\nrow_numbers = true",
    );
    let (views, warns) = mdgrid::views::load_views(&conf, &notes);
    assert_eq!(warns.len(), 2, "{warns:?}");
    assert!(
        warns.iter().any(|w| w.contains("display.tabs")),
        "{warns:?}"
    );
    assert!(
        warns.iter().any(|w| w.contains("display.bar_padding")),
        "{warns:?}"
    );
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].settings.display.tabs, None);
    assert_eq!(views[0].settings.display.row_numbers, Some(true));
    clean(&conf);
}

#[test]
fn test_bad_look_dates_edit_values_warn() {
    // [utest -> req~screen.view-settings-lenient~1] look のテーマの知らない名前・look.style の知らない値・dates の文字列でない値・edit の知らない項目 → それぞれ警告。ビューは残る。
    let (conf, notes) = views_toml(
        "layers",
        "[table.view.settings.look]\ntheme = \"nope\"\n[table.view.settings.look.style]\ngroups = \"zzz\"\n[table.view.settings.dates]\nformat = 7\n[table.view.settings.edit]\nbogus = 1",
    );
    let (views, warns) = mdgrid::views::load_views(&conf, &notes);
    for path in [
        "table.view.settings.look.theme",
        "table.view.settings.look.style.groups",
        "table.view.settings.dates.format",
        "table.view.settings.edit.bogus",
    ] {
        assert!(warns.iter().any(|w| w.contains(path)), "{path}: {warns:?}");
    }
    assert_eq!(warns.len(), 4, "{warns:?}");
    assert_eq!(views.len(), 1);
    clean(&conf);
}

#[test]
fn test_good_view_settings_have_no_warning() {
    // [utest -> req~screen.view-settings-lenient~1] 正しい値だけなら警告は無く、値はそのまま持つ。
    let (conf, notes) = views_toml(
        "good",
        "[table.view.settings.display]\nzebra = false\ntabs = \"always\"\n[table.view.settings.look]\ntheme = \"nord\"\n[table.view.settings.look.style]\ngroups = \"rule\"",
    );
    let (views, warns) = mdgrid::views::load_views(&conf, &notes);
    assert!(warns.is_empty(), "{warns:?}");
    assert_eq!(views[0].settings.display.zebra, Some(false));
    assert_eq!(
        views[0].settings.display.tabs,
        Some(mdgrid::display::TabsMode::Always)
    );
    assert!(!views[0].settings.look.is_empty());
    clean(&conf);
}
