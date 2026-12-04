//! 読めないビューを `--view` で名指ししたときの出力(screen.view-settings-lenient): 「ビューが無い」の前に、
//! 読めなかった理由を出す。本物の実行ファイルを動かす。環境変数は書き換えない(子の環境だけ)。

use std::process::Command;

#[test]
fn test_unreadable_view_says_why_before_no_such_view() {
    // [stest -> req~screen.view-settings-lenient~1] 設定の形がこわれたビュー w(group が表でない)しか無い対象で --view w --print → 標準エラーに、views.toml の読めなかった理由が「ビューが無い」より前に出る。
    let root = std::env::temp_dir().join(format!("mdgrid-lenient-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (conf, notes) = (root.join("config/mdgrid"), root.join("notes"));
    std::fs::create_dir_all(&conf).unwrap();
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("a.md"), "---\nstatus: todo\n---\n").unwrap();
    let p = toml::Value::String(
        std::fs::canonicalize(&notes)
            .unwrap()
            .to_string_lossy()
            .into_owned(),
    );
    std::fs::write(
        conf.join("views.toml"),
        format!("[[table]]\npath = {p}\n[[table.view]]\nname = \"w\"\n[table.view.settings]\ngroup = \"status\"\n"),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mdgrid"))
        .args([notes.to_str().unwrap(), "--print", "--view", "w"])
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_STATE_HOME", root.join("state"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!out.status.success(), "{err}");
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 2, "{err}");
    assert!(
        lines[0].contains("views.toml") && lines[0].contains("settings.group"),
        "{err}"
    );
    assert!(
        lines[1].contains('w') && !lines[1].contains("views.toml"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
