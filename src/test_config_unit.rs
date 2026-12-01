use super::*;

/// 文字の並び(1字が1つの列)。
fn cols(s: &str) -> Vec<String> {
    s.chars().map(String::from).collect()
}

#[test]
fn test_follow_order_keeps_moves_that_do_not_conflict() {
    // [utest -> req~screen.state-store-follow-order~1] 印の order が abc で c を先頭に動かした(cab)あと、印が axbc に
    // なれば cax b。印が変わらなければ覚えた並びのまま。印が消した列は戻さない。
    assert_eq!(
        follow_order(&cols("abc"), &cols("cab"), &cols("axbc")),
        cols("caxb")
    );
    assert_eq!(
        follow_order(&cols("abc"), &cols("cab"), &cols("abc")),
        cols("cab")
    );
    assert_eq!(
        follow_order(&cols("abc"), &cols("cab"), &cols("ab")),
        cols("ab")
    );
}

#[test]
fn test_follow_order_marker_wins_on_conflict() {
    // [utest -> req~screen.state-store-follow-order~1] 人が c を b の前に動かし(acb)、印も c を先頭に動かした(cab)
    // ときは、食い違うので印のまま(cab)。人が動かした列の直前の列を印が動かしたときも印のまま。
    assert_eq!(
        follow_order(&cols("abc"), &cols("acb"), &cols("cab")),
        cols("cab")
    );
    // 人は b を d の後ろに動かした(acdb)が、印は d を c の前に動かした(abdc): b を置く基準の d を印が動かしたので、
    // 印の並びのまま。
    assert_eq!(
        follow_order(&cols("abcd"), &cols("acdb"), &cols("abdc")),
        cols("abdc")
    );
}

#[test]
fn test_sr_8_blank_is_same_as_empty() {
    // [utest -> req~screen.editor-choice~2, req~screen.editor-fallback~1, req~screen.editor-no-shell~1] 空白だけの値も空とみなし、次の候補へ進む。
    assert_eq!(resolve_editor(None, Some(" "), Some("nvim")), "nvim");
    assert_eq!(resolve_editor(Some("  "), Some("\t"), Some("nvim")), "nvim");
    assert_eq!(
        resolve_editor(Some(" "), Some(" "), Some(" ")),
        DEFAULT_EDITOR
    );
    // 空白でない値は前後の空白も含めてそのまま(単語分けは起動の側)。
    assert_eq!(resolve_editor(Some(" hx "), None, None), " hx ");
    // 設定の editor = "  " は警告なしに None。
    let (c, w) = parse("editor = \"  \"\n").unwrap();
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(c.editor, None);
    assert_eq!(c, Config::default());
}

/// 項目 `item` に TOML の値 `value` を書いた文(区画の下の項目は区画の見出しの下に)。
fn at(item: &Item, value: &str) -> String {
    match item.section() {
        "" => format!("{} = {value}\n", item.leaf()),
        sec => format!("[{sec}]\n{} = {value}\n", item.leaf()),
    }
}

/// 項目の例の文。
fn example(item: &Item) -> String {
    format!("{}\n", item.example)
}

#[test]
fn test_cli_12_every_item_is_read() {
    // [utest -> req~cli.config-docs~2] 項目の表(ITEMS)の道筋はどれも parse が読む: どの型にも合わない値で、その項目の型の警告が出る
    // (表にあって読み取りの無い項目は、知らない項目の警告も型の警告も出ないので、ここで落ちる)。
    for item in ITEMS {
        let text = at(item, "[[1]]");
        let (c, w) = parse(&text).unwrap();
        assert_eq!(c, Config::default(), "{}", item.path);
        assert_eq!(w.len(), 1, "{}: {w:?}", item.path);
        assert!(
            w[0].contains(&format!(": {}: ", item.path)) && !w[0].contains("知らない項目"),
            "{}: {w:?}",
            item.path
        );
    }
}

#[test]
fn test_cli_12_items_have_descriptions() {
    // [utest -> req~cli.config-docs~2] 項目の表の各行に型・英語と日本語の説明・例がある。既定で書かない項目は、例だけを出す項目。
    for item in ITEMS {
        assert!(
            !item.ty.is_empty()
                && !item.en.is_empty()
                && !item.ja.is_empty()
                && !item.example.is_empty(),
            "{}",
            item.path
        );
    }
    let no_default: Vec<&str> = ITEMS
        .iter()
        .filter(|i| i.default.is_none())
        .map(|i| i.path)
        .collect();
    assert_eq!(
        no_default,
        [
            "editor",
            "use",
            "look.style",
            "look.columns",
            "look.colors",
            "new_note",
            "keys",
            "keys.base",
            "templates",
            "conditions",
            "notices",
            "notify",
        ]
    );
    // 例はどれも警告なしに読める(use の例は、そのテンプレートを足して読む)。
    for item in ITEMS {
        let mut text = example(item);
        if item.path == "use" {
            text.push_str("[templates.night.look]\ntheme = \"dracula\"\n");
        }
        let (c, w) = parse(&text).unwrap();
        assert!(w.is_empty(), "{}: {w:?}", item.path);
        let mut rw = Vec::new();
        crate::profile::resolve(&[c.layer()], &c.templates, &mut rw);
        assert!(rw.is_empty(), "{}: {rw:?}", item.path);
    }
}

#[test]
fn test_sr_11_save_state_removes_stale_tmp_files() {
    // [utest -> req~screen.state-separate~1] 前の保存が途中で止まって残した同じ name の一時ファイルは、次の保存で消える。
    // ほかの name の一時ファイルと状態のファイルには触らない。
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "mdgrid-config-unit-{}-{}",
        std::process::id(),
        nanos
    ));
    let dir = root.join("state");
    let notes = root.join("notes");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&notes).unwrap();

    let name = state_file_name(&target_key(&notes), "表");
    let stale1 = dir.join(format!(".{name}.tmp.99999"));
    let stale2 = dir.join(format!(".{name}.tmp.12345"));
    let other = dir.join(format!(".{}.tmp.1", state_file_name("/other", "表")));
    for p in [&stale1, &stale2, &other] {
        std::fs::write(p, "half").unwrap();
    }

    let st = ViewState {
        order: vec!["title".to_string()],
        ..ViewState::default()
    };
    save_state(&dir, &notes, "表", &st).unwrap();

    assert!(!stale1.exists(), "残った一時ファイルが消えていない");
    assert!(!stale2.exists(), "残った一時ファイルが消えていない");
    assert!(other.exists(), "ほかの name の一時ファイルを消した");
    assert_eq!(load_state(&dir, &notes, "表"), st);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut want = vec![
        name,
        other.file_name().unwrap().to_string_lossy().into_owned(),
    ];
    want.sort();
    assert_eq!(names, want);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn test_ce_22_config_date_items_wrong_types_warn() {
    // [utest -> req~cell-edit.date-format-display~2, req~cell-edit.calendar-keys-marks~1, req~cell-edit.calendar-keys-week-start~2, req~cell-edit.calendar-keys-keep-time~1, req~cli.config-file-location~1, req~cli.config-file-items~1, req~cli.config-file-warn-only~1, req~cli.config-file-warning-form~2] 文字列でない dates.format・week_start、大文字の "Mon" は警告にして既定のまま。
    use crate::types::{DateFormat, WeekStart};
    let (c, w) = parse("[dates]\nformat = 1\nweek_start = \"Mon\"\n").unwrap();
    let r = c.resolved();
    assert_eq!(r.date_format, DateFormat::iso());
    assert_eq!(r.week_start, WeekStart::Sun);
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w.iter().any(|s| s.contains("dates.format")), "{w:?}");
    assert!(w.iter().any(|s| s.contains("dates.week_start")), "{w:?}");
    // 改行を含む形の警告も1行。
    let (_, w) = parse("[dates]\nformat = \"MM\\nDD\"\n").unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(!w[0].contains('\n'), "{w:?}");
}

#[test]
fn test_nv_23_config_search_bar() {
    // [utest -> req~navigation.search-box-padding-default~1, req~navigation.search-box-hide~1, req~cli.config-file-warn-only~1] 検索の欄は既定で出す。`[display] search_bar = false` で出さない。型の違う値は警告にして既定のまま。
    let bar = |text: &str| {
        let (c, w) = parse(text).unwrap();
        (c.resolved().display.search_bar, w)
    };
    let (on, w) = bar("");
    assert!(on && w.is_empty());
    let (on, w) = bar("[display]\nsearch_bar = false\n");
    assert!(!on);
    assert!(w.is_empty(), "知っている項目なので警告しない: {w:?}");
    let (on, w) = bar("[display]\nsearch_bar = \"no\"\n");
    assert!(on);
    assert_eq!(w.len(), 1);
    assert!(w[0].contains("display.search_bar"), "{w:?}");
    // 綴りの違う項目は知らない項目の警告。
    let (on, w) = bar("[display]\nsearchbar = false\n");
    assert!(on);
    assert!(
        w[0].contains("知らない項目") && w[0].contains("display.searchbar"),
        "{w:?}"
    );
}
