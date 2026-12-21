//! [cli.agent-skill] AI エージェント向けのスキル(SKILL.md)とプラグインのマニフェスト。
//! specs/_history/decidespec/_changes/2026-10-14-agent-skill.md。スキルの `sh` の囲みを本物の実行ファイルで動かし、
//! マニフェストの版が Cargo.toml の版と揃うことを確かめる。

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read_json(rel: &str) -> serde_json::Value {
    let p = repo().join(rel);
    let text = std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("{rel} が読めません({}): {e}", p.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel} が JSON として読めません: {e}"))
}

/// 索引の plugins から name が "mdgrid" のものを探す。
fn find_mdgrid<'a>(index: &'a serde_json::Value, rel: &str) -> &'a serde_json::Value {
    index["plugins"]
        .as_array()
        .unwrap_or_else(|| panic!("{rel} に plugins の配列がありません"))
        .iter()
        .find(|p| p["name"] == "mdgrid")
        .unwrap_or_else(|| panic!("{rel} に name が mdgrid のプラグインがありません"))
}

// [stest -> req~cli.agent-skill-plugin~1, req~cli.agent-skill-version~1]
#[test]
fn test_cli_22_plugin_versions_match_crate() {
    let crate_version = env!("CARGO_PKG_VERSION");
    for rel in [
        "plugins/mdgrid/.claude-plugin/plugin.json",
        "plugins/mdgrid/.codex-plugin/plugin.json",
        "plugins/mdgrid/plugin.json",
    ] {
        let v = read_json(rel);
        assert_eq!(
            v["version"].as_str(),
            Some(crate_version),
            "{rel} の version が Cargo.toml の版({crate_version})と違います"
        );
    }

    let rel = ".claude-plugin/marketplace.json";
    let claude = read_json(rel);
    let p = find_mdgrid(&claude, rel);
    assert_eq!(
        p["source"].as_str(),
        Some("./plugins/mdgrid"),
        "{rel} の mdgrid の source が ./plugins/mdgrid ではありません: {}",
        p["source"]
    );

    let rel = ".agents/plugins/marketplace.json";
    let codex = read_json(rel);
    let p = find_mdgrid(&codex, rel);
    assert_eq!(
        p["source"]["source"].as_str(),
        Some("local"),
        "{rel} の mdgrid の source.source が local ではありません: {}",
        p["source"]
    );
    assert_eq!(
        p["source"]["path"].as_str(),
        Some("./plugins/mdgrid"),
        "{rel} の mdgrid の source.path が ./plugins/mdgrid ではありません: {}",
        p["source"]
    );
}

// [stest -> req~ai.connector-plugin~1]
#[test]
fn test_ai_connector_plugin_starts_mdgrid_mcp_without_a_path() {
    // Claude Code のプラグインの .mcp.json は、名前 mdgrid のつなぎ先1つで `mdgrid --mcp` を起動する。
    let v = read_json("plugins/mdgrid/.mcp.json");
    let servers = v["mcpServers"].as_object().expect("mcpServers");
    assert_eq!(servers.keys().collect::<Vec<_>>(), ["mdgrid"]);
    assert_eq!(servers["mdgrid"]["command"], "mdgrid");
    assert_eq!(servers["mdgrid"]["args"], serde_json::json!(["--mcp"]));
}

// [stest -> req~ai.connector-bundle~1]
#[test]
fn test_ai_connector_bundle_manifest_runs_the_bundled_binary() {
    // 拡張(MCP Bundle)のマニフェストは、同梱した実行ファイルを `--mcp` で起動し、版は crate と同じ。
    let v = read_json("packaging/mcpb/manifest.json");
    assert_eq!(v["name"], "mdgrid");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["server"]["type"], "binary");
    assert_eq!(
        v["server"]["mcp_config"]["args"],
        serde_json::json!(["--mcp"])
    );
    assert_eq!(
        v["server"]["mcp_config"]["command"],
        "${__dirname}/server/mdgrid"
    );
}

/// 情報の文字列がちょうど `sh` の囲みの中身を、上から順に取り出す。
#[cfg(unix)]
fn sh_blocks(md: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut cur: Option<(String, bool)> = None; // (中身, sh か)
    let mut fence = String::new();
    for line in md.lines() {
        let t = line.trim_start();
        match &mut cur {
            None => {
                let tick = t.starts_with("```");
                let tilde = t.starts_with("~~~");
                if tick || tilde {
                    let ch = if tick { '`' } else { '~' };
                    let n = t.chars().take_while(|&c| c == ch).count();
                    fence = std::iter::repeat_n(ch, n).collect();
                    let info = t[n..].trim();
                    cur = Some((String::new(), info == "sh"));
                }
            }
            Some((body, is_sh)) => {
                if t.starts_with(fence.as_str())
                    && t.trim_end()
                        .chars()
                        .all(|c| c == fence.chars().next().unwrap())
                {
                    if *is_sh {
                        blocks.push(std::mem::take(body));
                    }
                    cur = None;
                } else {
                    body.push_str(line);
                    body.push('\n');
                }
            }
        }
    }
    blocks
}

#[cfg(unix)]
fn fixture() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("mdgrid-agent-skill-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(root.join(".obsidian")).unwrap();
    std::fs::create_dir_all(root.join("tasks")).unwrap();
    for (f, t) in [
        (
            "write-report.md",
            "---\nstatus: todo\ndue: 2026-11-03\npriority: 2\n---\n\n報告を書く\n",
        ),
        (
            "fix-login.md",
            "---\nstatus: doing\ndue: 2026-10-20\npriority: 3\n---\n\nログインを直す\n",
        ),
        (
            "order-paper.md",
            "---\nstatus: done\ndue: 2026-10-01\npriority: 1\n---\n\n紙を頼む\n",
        ),
    ] {
        std::fs::write(root.join("tasks").join(f), t).unwrap();
    }
    std::fs::write(
        root.join("tasks.base"),
        "filters:\n  and:\n    - file.inFolder(\"tasks\")\nviews:\n  - type: table\n    name: Open\n    filters:\n      and:\n        - 'status != \"done\"'\n    order:\n      - file.name\n      - status\n      - due\n      - priority\n",
    )
    .unwrap();
    root
}

#[cfg(unix)]
fn command(root: &Path, program: &str) -> std::process::Command {
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_mdgrid"));
    let bin_dir = bin.parent().unwrap().to_path_buf();
    let mut path = std::ffi::OsString::from(bin_dir.as_os_str());
    if let Some(old) = std::env::var_os("PATH") {
        path.push(":");
        path.push(old);
    }
    let mut c = std::process::Command::new(program);
    c.current_dir(root)
        .env("PATH", path)
        .env("XDG_CONFIG_HOME", root.join(".cfg"))
        .env("XDG_STATE_HOME", root.join(".state"))
        .env_remove("MDGRID_CONFIG");
    c
}

// [stest -> req~cli.agent-skill-examples-run~1]
#[cfg(unix)]
#[test]
fn test_cli_22_skill_examples_run() {
    let root = fixture();

    // 見本そのものが壊れていないこと(3行のノートが読める)。
    let out = command(&root, "mdgrid")
        .args(["tasks", "--print", "--format", "csv"])
        .output()
        .expect("mdgrid を起動できません");
    assert!(
        out.status.success(),
        "見本の --print が失敗: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let csv = String::from_utf8_lossy(&out.stdout);
    let data_rows = csv.lines().skip(1).filter(|l| !l.trim().is_empty()).count();
    assert_eq!(data_rows, 3, "見本の tasks/ は3行のはず:\n{csv}");
    // 見本の tasks.base のビュー Open は done を除く2行。
    let out = command(&root, "mdgrid")
        .args(["tasks.base", "--view", "Open", "--print", "--format", "csv"])
        .output()
        .expect("mdgrid を起動できません");
    assert!(
        out.status.success(),
        "見本の tasks.base の --print が失敗: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let csv = String::from_utf8_lossy(&out.stdout);
    let data_rows = csv.lines().skip(1).filter(|l| !l.trim().is_empty()).count();
    assert_eq!(
        data_rows, 2,
        "見本の tasks.base の Open は2行のはず:\n{csv}"
    );

    let rel = "plugins/mdgrid/skills/mdgrid/SKILL.md";
    let skill = repo().join(rel);
    let md = std::fs::read_to_string(&skill)
        .unwrap_or_else(|e| panic!("{rel} が読めません({}): {e}", skill.display()));
    let blocks = sh_blocks(&md);
    assert!(!blocks.is_empty(), "{rel} に `sh` の囲みが1つもありません");

    for (i, block) in blocks.iter().enumerate() {
        let out = command(&root, "sh")
            .args(["-e", "-c", block])
            .output()
            .expect("sh を起動できません");
        assert!(
            out.status.success(),
            "{rel} の {} 番目の sh の囲みが失敗(終了 {:?}):\n--- block ---\n{block}--- stdout ---\n{}\n--- stderr ---\n{}",
            i + 1,
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
    }

    let active = root.join("active.md");
    let text = std::fs::read_to_string(&active)
        .unwrap_or_else(|e| panic!("例を動かしたあとに active.md がありません: {e}"));
    let table: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with('|'))
        .collect();
    assert!(
        table.len() >= 2,
        "active.md が Markdown の表ではありません:\n{text}"
    );
    let is_sep = |l: &str| l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) && l.contains('-');
    assert!(
        is_sep(table[1]),
        "active.md の2行目が表の区切りではありません:\n{text}"
    );
    let rows: Vec<&str> = table[2..].iter().copied().filter(|l| !is_sep(l)).collect();
    assert_eq!(rows.len(), 2, "active.md のデータの行は2つのはず:\n{text}");
    assert_eq!(
        rows.iter().filter(|r| r.contains("todo")).count(),
        1,
        "todo の行が1つのはず:\n{text}"
    );
    assert_eq!(
        rows.iter().filter(|r| r.contains("doing")).count(),
        1,
        "doing の行が1つのはず:\n{text}"
    );
    assert!(
        rows.iter().all(|r| !r.contains("done")),
        "done の行があってはいけません:\n{text}"
    );
}

// [stest -> req~cli.agent-skill-apply-stale~1]
#[test]
fn test_skill_tells_keep_rev_and_reexport() {
    // スキルに、`_rev` の列を残すことと、書き出したあとに変わったと止まったら書き出し直して同じ直しをやり直す手順がある。
    let rel = "plugins/mdgrid/skills/mdgrid/SKILL.md";
    let md = std::fs::read_to_string(repo().join(rel)).unwrap();
    assert!(md.contains("`_rev`"), "{rel} に `_rev` が無い");
    assert!(
        md.to_lowercase().contains("export it again") && md.contains("redo"),
        "{rel} に書き出し直してやり直す手順が無い"
    );
}

// [stest -> req~ai.skill-propose~1]
#[test]
fn test_skill_tells_propose_instead_of_yes() {
    // スキルに、`--propose` を使う手順と、案は人が画面の「AI の案を見る」で受けること、`--yes` は人が頼んだときだけであることがある。
    let rel = "plugins/mdgrid/skills/mdgrid/SKILL.md";
    let md = std::fs::read_to_string(repo().join(rel)).unwrap();
    assert!(md.contains("--propose"), "{rel} に --propose が無い");
    assert!(
        md.contains("Show AI proposals"),
        "{rel} に画面で受ける手順が無い"
    );
    assert!(
        md.contains("only when the user asks"),
        "{rel} に --yes は人が頼んだときだけとある文が無い"
    );
}

// ---- CLI から AI に使い方を伝える(ai.agent-guide・ai.no-terminal-hint・ai.help-lists-ai) ----

/// 空の設定のフォルダと、ノートが1つあるフォルダ `notes` を持つ一時フォルダ。
fn guide_home(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("mdgrid-guide-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("config/mdgrid")).unwrap();
    std::fs::create_dir_all(root.join("notes")).unwrap();
    std::fs::write(root.join("notes/a.md"), "---\nstatus: todo\n---\n").unwrap();
    root
}

/// 本物の実行ファイルを、端末でない標準の入出力で走らせる(言語は `LANG` か、設定の `language`)。
fn run_plain(root: &Path, lang: &str, args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_mdgrid"))
        .args(args)
        .current_dir(root)
        .env("LANG", lang)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("MDGRID_CONFIG")
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_STATE_HOME", root.join("state"))
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

// [stest -> req~ai.agent-guide~1]
#[test]
fn test_ai_agent_guide_prints_the_skill_body() {
    let root = guide_home("print");
    let out = run_plain(&root, "en_US.UTF-8", &["--agent-guide"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // 期待: SKILL.md から頭のフロントマター(`---` から `---` まで)を除いた本文。
    let skill = std::fs::read_to_string(repo().join("plugins/mdgrid/skills/mdgrid/SKILL.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut parts = skill.splitn(3, "---\n");
    assert_eq!(
        parts.next(),
        Some(""),
        "SKILL.md がフロントマターで始まらない"
    );
    let front = parts.next().unwrap();
    assert!(front.contains("name: mdgrid"), "{front}");
    let body = parts.next().unwrap().trim_start_matches('\n');
    assert!(body.starts_with("# mdgrid"), "本文が見出しで始まらない");
    let got = String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n");
    let note = got
        .strip_prefix(body.trim_end())
        .unwrap_or_else(|| panic!("手引きが SKILL.md の本文で始まらない:\n{got}"));
    // 本文のあとに、プラグインの案内。
    for want in [
        "S6U5/mdgrid",
        "/plugin marketplace add S6U5/mdgrid\n",
        "/plugin install mdgrid@mdgrid\n",
        "do not install it without asking",
    ] {
        assert!(note.contains(want), "案内に {want:?} が無い:\n{note}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

// [stest -> req~ai.no-terminal-hint~1]
#[test]
fn test_ai_no_terminal_reason_points_to_help_and_agent_guide() {
    let root = guide_home("tty");
    for lang in ["ja_JP.UTF-8", "en_US.UTF-8"] {
        let out = run_plain(&root, lang, &["notes"]);
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(2), "{lang}: {err}");
        assert!(out.stdout.is_empty(), "{lang}: 標準出力が空でない");
        assert_eq!(err.trim_end().lines().count(), 1, "{lang}: {err}");
        assert!(err.contains("mdgrid --help"), "{lang}: {err}");
        assert!(err.contains("mdgrid --agent-guide"), "{lang}: {err}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

// [stest -> req~ai.help-lists-ai~1]
#[test]
fn test_ai_help_lists_mcp_propose_and_agent_guide_in_every_language() {
    let root = guide_home("help");
    let langs = [
        "en", "ja", "zh-CN", "zh-TW", "ko", "es", "fr", "de", "pt-BR",
    ];
    let mut seen = std::collections::BTreeSet::new();
    for lang in langs {
        std::fs::write(
            root.join("config/mdgrid/config.toml"),
            format!("language = \"{lang}\"\n"),
        )
        .unwrap();
        let out = run_plain(&root, "en_US.UTF-8", &["--help"]);
        assert_eq!(out.status.code(), Some(0), "{lang}");
        let help = String::from_utf8_lossy(&out.stdout).into_owned();
        for flag in ["--mcp", "--propose", "--agent-guide"] {
            assert!(
                help.lines().any(|l| l.trim_start().starts_with(flag)),
                "{lang}: --help に {flag} の説明の行が無い\n{help}"
            );
        }
        // 旗の説明の一覧より前に、手引きを勧める文の行(書式の行でも旗の説明の行でもない)。
        let first_option = help
            .lines()
            .position(|l| l.trim_start().starts_with("--view"))
            .unwrap_or_else(|| panic!("{lang}: --view の説明の行が無い"));
        assert!(
            help.lines().take(first_option).any(|l| {
                let t = l.trim_start();
                t.contains("`mdgrid --agent-guide`")
                    && !t.starts_with("mdgrid")
                    && !t.starts_with("--")
            }),
            "{lang}: 旗の説明の前に、手引きを勧める行が無い\n{help}"
        );
        seen.insert(help);
    }
    // 設定の language がどれも効いていること(9つの言語で --help の文が違う)。
    assert_eq!(seen.len(), langs.len());
    let _ = std::fs::remove_dir_all(&root);
}

// [stest -> req~ai.skill-create~1]
#[test]
fn test_skill_tells_how_to_create_a_note_and_its_description_covers_adding() {
    let rel = "plugins/mdgrid/skills/mdgrid/SKILL.md";
    let md = std::fs::read_to_string(repo().join(rel))
        .unwrap()
        .replace("\r\n", "\n");
    let mut parts = md.splitn(3, "---\n");
    parts.next();
    let front = parts.next().unwrap();
    let body = parts.next().unwrap();
    assert!(
        body.contains("--new-note") && body.contains("--set"),
        "{rel}"
    );
    assert!(body.contains("--print-config --resolved"), "{rel}");
    let description = front
        .lines()
        .find_map(|l| l.strip_prefix("description: "))
        .unwrap_or_else(|| panic!("{rel} に description が無い"));
    for want in ["mdgrid", "add", "update", "タスクを追加して"] {
        assert!(
            description.contains(want),
            "description に {want:?} が無い: {description}"
        );
    }
}

// [utest -> req~routine.rule-type-describe~1]
#[test]
fn test_ai_agent_guide_lists_repeat_rule_forms() {
    // `--agent-guide` に、決まりの書き方の一覧(英語と日本語)と、CLI と MCP のそれぞれで決まりの列を書く例が出る。
    let root = guide_home("rules");
    let out = run_plain(&root, "en_US.UTF-8", &["--agent-guide"]);
    assert_eq!(out.status.code(), Some(0));
    let got = String::from_utf8(out.stdout).unwrap();
    for want in [
        "## Repeat rules",
        "every 3m",
        "3ヶ月ごと",
        "monthly 2nd tue",
        "毎月 第2火曜",
        "--new-note \"Team meeting\" --set repeat=",
        "`create` with",
        "`update` with",
    ] {
        assert!(got.contains(want), "{want}");
    }
}
