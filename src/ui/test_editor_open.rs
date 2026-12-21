//! ノートをエディタで開くやり方(screen.editor-open-mode ほか。editor_open.rs)。期待値は要求の受け入れの例から
//! 取った。外の道具(wezterm・tmux・nvim)は呼ばず、呼んだ命令を記録する偽の口で確かめる。本物の実行ファイルで
//! 区画と nvim を使う流れは tests/test_editor_open_e2e.rs で見る。

use super::editor_open::*;
use mdgrid::config::{parse, EditorOpen};
use mdgrid::i18n::Msg;
use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn strs(v: &[OsString]) -> Vec<String> {
    v.iter().map(|s| s.to_string_lossy().into_owned()).collect()
}

/// 一時フォルダ(待ち受けの所を置く)。
struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let d =
            std::env::temp_dir().join(format!("mdgrid-eo-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 偽の外の道具: 呼んだ命令を記録し、`split-pane`・`split-window` には区画の番号を返し、`--listen` の所を作る
/// (nvim が待ち受けを始めたのと同じ)。`fail` に当たる命令は失敗にする。
/// 失敗にする命令の見分け。
type Refuse = Box<dyn Fn(&[String]) -> bool>;

struct Fake {
    calls: RefCell<Vec<Vec<String>>>,
    fail: Refuse,
}

impl Fake {
    fn new() -> Fake {
        Fake::failing(|_| false)
    }

    fn failing(f: impl Fn(&[String]) -> bool + 'static) -> Fake {
        Fake {
            calls: RefCell::default(),
            fail: Box::new(f),
        }
    }

    fn run(&self, argv: &[OsString]) -> Result<String, String> {
        let a = strs(argv);
        self.calls.borrow_mut().push(a.clone());
        if (self.fail)(&a) {
            return Err("refused".into());
        }
        if let Some(i) = a.iter().position(|x| x == "--listen") {
            std::fs::write(&a[i + 1], "").unwrap();
        }
        if a.iter().any(|x| x == "split-pane" || x == "split-window") {
            return Ok("42\n".into());
        }
        Ok(String::new())
    }

    fn calls(&self) -> Vec<Vec<String>> {
        self.calls.borrow().clone()
    }

    fn count(&self, word: &str) -> usize {
        self.calls()
            .iter()
            .filter(|c| c.iter().any(|x| x == word))
            .count()
    }
}

fn wezterm(k: &str) -> Option<String> {
    (k == "WEZTERM_PANE").then(|| "7".to_string())
}

fn plain_env(_: &str) -> Option<String> {
    None
}

fn open(
    mode: EditorOpen,
    state: &mut Option<Companion>,
    editor: &str,
    sock: &Path,
    path: &str,
    env: &dyn Fn(&str) -> Option<String>,
    fake: &Fake,
) -> Opened {
    let ctx = Ctx {
        sock,
        env,
        wait: Duration::from_millis(200),
    };
    open_with(mode, state, editor, Path::new(path), &ctx, &mut |a| {
        fake.run(a)
    })
}

#[test]
fn test_default_open_mode_is_here_and_unknown_value_warns() {
    // [utest -> req~screen.editor-open-mode~1] 設定に editor_open が無い → 今まで通り同じ端末で開く(外の道具を
    // 呼ばない)。読めない値 → 警告を出して here。
    let (c, w) = parse("").unwrap();
    assert_eq!(c.editor_open, EditorOpen::Here);
    assert!(w.is_empty(), "{w:?}");
    let (c, w) = parse("editor_open = \"fast\"\n").unwrap();
    assert_eq!(c.editor_open, EditorOpen::Here);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("editor_open"), "{w:?}");
    for (name, mode) in [
        ("here", EditorOpen::Here),
        ("companion", EditorOpen::Companion),
        ("remote", EditorOpen::Remote),
        ("split", EditorOpen::Split),
    ] {
        let (c, w) = parse(&format!("editor_open = \"{name}\"\n")).unwrap();
        assert_eq!(c.editor_open, mode, "{name}");
        assert!(w.is_empty(), "{name}: {w:?}");
    }
    let fake = Fake::new();
    let t = Tmp::new("here");
    let got = open(
        EditorOpen::Here,
        &mut None,
        "nvim",
        &t.0.join("s"),
        "/n/a.md",
        &wezterm,
        &fake,
    );
    assert_eq!(got, Opened::Here(None));
    assert!(fake.calls().is_empty());
}

#[test]
fn test_companion_starts_one_nvim_beside_and_keeps_the_key_on_mdgrid() {
    // [utest -> req~screen.editor-companion~1] editor = "nvim"・editor_open = "companion"、WezTerm の区画の中で
    // 起動 → 右に区画が1つでき、そこで nvim が待ち受けを始め、キーは mdgrid の区画のまま。
    let t = Tmp::new("start");
    let sock = t.0.join("mdgrid-1-nvim.sock");
    let fake = Fake::new();
    start("nvim -u light.lua", &sock, &wezterm, &mut |a| fake.run(a)).expect("立ち上がる");
    let s = sock.display().to_string();
    assert_eq!(
        fake.calls(),
        [
            vec![
                "wezterm",
                "cli",
                "split-pane",
                "--right",
                "--percent",
                "50",
                "--pane-id",
                "7",
                "--",
                "nvim",
                "-u",
                "light.lua",
                "--listen",
                &s,
            ],
            vec!["wezterm", "cli", "activate-pane", "--pane-id", "7"],
        ]
    );
    // tmux では -d でキーを mdgrid の区画に残す(移し戻す命令は要らない)。
    let tmux = |k: &str| (k == "TMUX").then(|| "/tmp/tmux-1/default,1,0".to_string());
    let fake = Fake::new();
    start("nvim", &sock, &tmux, &mut |a| fake.run(a)).expect("立ち上がる");
    assert_eq!(
        fake.calls(),
        [vec![
            "tmux",
            "split-window",
            "-h",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "nvim",
            "--listen",
            &s,
        ]]
    );
}

#[test]
fn test_companion_opens_each_note_in_the_same_nvim() {
    // [utest -> req~screen.editor-companion~1] 「a」で e、続けて「b」で e → 横の nvim が a.md、続けて b.md を開き、
    // そのたびに横の区画へ移る。新しい区画も新しい nvim も増えない。
    let t = Tmp::new("same");
    let sock = t.0.join("s.sock");
    let fake = Fake::new();
    let mut st = Some(start("nvim", &sock, &wezterm, &mut |a| fake.run(a)).unwrap());
    let a = open(
        EditorOpen::Companion,
        &mut st,
        "nvim",
        &sock,
        "/n/a.md",
        &wezterm,
        &fake,
    );
    let b = open(
        EditorOpen::Companion,
        &mut st,
        "nvim",
        &sock,
        "/n/b.md",
        &wezterm,
        &fake,
    );
    assert_eq!(a, Opened::Sent(Msg::EditorSentCompanion.fill(&[&"a.md"])));
    assert_eq!(b, Opened::Sent(Msg::EditorSentCompanion.fill(&[&"b.md"])));
    let calls = fake.calls();
    let s = sock.display().to_string();
    assert_eq!(calls[2], ["nvim", "--server", &s, "--remote", "/n/a.md"]);
    assert_eq!(
        calls[3],
        ["wezterm", "cli", "activate-pane", "--pane-id", "42"]
    );
    assert_eq!(calls[4], ["nvim", "--server", &s, "--remote", "/n/b.md"]);
    assert_eq!(
        calls[5],
        ["wezterm", "cli", "activate-pane", "--pane-id", "42"]
    );
    assert_eq!(calls.len(), 6, "{calls:?}");
    assert_eq!(fake.count("split-pane"), 1, "{calls:?}");
}

#[test]
fn test_companion_comes_back_after_its_nvim_was_closed() {
    // [utest -> req~screen.editor-companion~1] 横の区画の nvim を自分で閉じた(待ち受けの所が無い)→「a」で e →
    // 横の区画と nvim を立ち上げ直して a.md を開く。起動のときに立ち上げられなかったときも同じ。
    let t = Tmp::new("again");
    let sock = t.0.join("s.sock");
    let fake = Fake::new();
    let mut st = Some(start("nvim", &sock, &wezterm, &mut |a| fake.run(a)).unwrap());
    std::fs::remove_file(&sock).unwrap();
    let got = open(
        EditorOpen::Companion,
        &mut st,
        "nvim",
        &sock,
        "/n/a.md",
        &wezterm,
        &fake,
    );
    assert!(matches!(got, Opened::Sent(_)), "{got:?}");
    assert_eq!(fake.count("split-pane"), 2, "{:?}", fake.calls());
    assert!(fake
        .calls()
        .iter()
        .any(|c| c[3] == "--remote" && c[4] == "/n/a.md"));
    let fake = Fake::new();
    let mut none = None;
    let got = open(
        EditorOpen::Companion,
        &mut none,
        "nvim",
        &sock,
        "/n/a.md",
        &wezterm,
        &fake,
    );
    assert!(matches!(got, Opened::Sent(_)), "{got:?}");
    assert!(none.is_some());
}

#[test]
fn test_companion_quit_command_keeps_unsaved_buffers() {
    // [utest -> req~screen.editor-companion-close~1] 閉じるときに送る命令は、保存していないものがあれば閉じない :qa。
    let a = quit_argv("nvim".as_ref(), "/tmp/s.sock".as_ref());
    assert_eq!(
        strs(&a),
        [
            "nvim",
            "--server",
            "/tmp/s.sock",
            "--remote-send",
            "<C-\\><C-N>:qa<CR>"
        ]
    );
}

#[test]
fn test_fallback_reasons() {
    // [utest -> req~screen.editor-open-fallback~1] WezTerm でも tmux でもない・エディタが nvim でない・nvim の中でない・
    // 区画を作れない → 同じ端末で開く理由を返す。
    let t = Tmp::new("fallback");
    let sock = t.0.join("s.sock");
    let fake = Fake::new();
    let why = |m: Msg| Opened::Here(Some(m.text().to_string()));
    let no_mux = open(
        EditorOpen::Companion,
        &mut None,
        "nvim",
        &sock,
        "/n/a.md",
        &plain_env,
        &fake,
    );
    assert_eq!(no_mux, why(Msg::EditorWhyNoMux));
    let not_nvim = open(
        EditorOpen::Companion,
        &mut None,
        "hx",
        &sock,
        "/n/a.md",
        &wezterm,
        &fake,
    );
    assert_eq!(not_nvim, why(Msg::EditorWhyNotNvim));
    let no_parent = open(
        EditorOpen::Remote,
        &mut None,
        "nvim",
        &sock,
        "/n/a.md",
        &wezterm,
        &fake,
    );
    assert_eq!(no_parent, why(Msg::EditorWhyNoParent));
    let no_split = open(
        EditorOpen::Split,
        &mut None,
        "hx",
        &sock,
        "/n/a.md",
        &plain_env,
        &fake,
    );
    assert_eq!(no_split, why(Msg::EditorWhyNoMux));
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    let refuse = Fake::failing(|a| a.iter().any(|x| x == "split-pane"));
    let pane = open(
        EditorOpen::Split,
        &mut None,
        "hx",
        &sock,
        "/n/a.md",
        &wezterm,
        &refuse,
    );
    assert_eq!(
        pane,
        Opened::Here(Some(Msg::EditorWhyPane.fill(&[&"refused"])))
    );
}

#[test]
fn test_remote_opens_in_a_new_tab_of_the_parent_nvim() {
    // [utest -> req~screen.editor-remote~1] editor = "nvim"・editor_open = "remote"、NVIM に親の nvim の待ち受けの
    // 所 → 親の nvim に a.md を新しいタブで開く命令が送られる。
    let t = Tmp::new("remote");
    let fake = Fake::new();
    let env = |k: &str| (k == "NVIM").then(|| "/run/nvim.0".to_string());
    let got = open(
        EditorOpen::Remote,
        &mut None,
        "nvim",
        &t.0.join("s"),
        "/n/a.md",
        &env,
        &fake,
    );
    assert_eq!(got, Opened::Sent(Msg::EditorSentRemote.fill(&[&"a.md"])));
    assert_eq!(
        fake.calls(),
        [["nvim", "--server", "/run/nvim.0", "--remote-tab", "/n/a.md"]]
    );
}

#[test]
fn test_split_opens_the_editor_in_a_new_pane() {
    // [utest -> req~screen.editor-split~1] editor = "hx"・editor_open = "split"、WezTerm の区画の中 →「a」で e →
    // 右に区画ができて hx が a.md を開く。
    let t = Tmp::new("split");
    let fake = Fake::new();
    let got = open(
        EditorOpen::Split,
        &mut None,
        "hx",
        &t.0.join("s"),
        "/n/a b.md",
        &wezterm,
        &fake,
    );
    assert_eq!(got, Opened::Sent(Msg::EditorSentSplit.fill(&[&"a b.md"])));
    assert_eq!(
        fake.calls(),
        [[
            "wezterm",
            "cli",
            "split-pane",
            "--right",
            "--percent",
            "50",
            "--pane-id",
            "7",
            "--",
            "hx",
            "/n/a b.md"
        ]]
    );
    // tmux では、キーを新しい区画へ移す(-d を付けない)。
    let tmux = |k: &str| (k == "TMUX").then(|| "/tmp/tmux-1/default,1,0".to_string());
    let fake = Fake::new();
    let _ = open(
        EditorOpen::Split,
        &mut None,
        "hx",
        &t.0.join("s"),
        "/n/a.md",
        &tmux,
        &fake,
    );
    assert_eq!(
        fake.calls(),
        [[
            "tmux",
            "split-window",
            "-h",
            "-P",
            "-F",
            "#{pane_id}",
            "hx",
            "/n/a.md"
        ]]
    );
}

#[test]
fn test_detect_mux_and_nvim_names() {
    // [no-req: 補助の関数の確かめ(WezTerm を先に見る・nvim の名前・待ち受けの所の名前)]
    let both = |k: &str| match k {
        "WEZTERM_PANE" => Some("3".to_string()),
        "TMUX" => Some("x".to_string()),
        _ => None,
    };
    assert_eq!(detect_mux(&both), Some(Mux::Wezterm { pane: "3".into() }));
    assert_eq!(
        detect_mux(&|k: &str| (k == "TMUX").then(|| "x".to_string())),
        Some(Mux::Tmux)
    );
    assert_eq!(detect_mux(&plain_env), None);
    assert!(is_nvim("nvim".as_ref()));
    assert!(is_nvim("/opt/homebrew/bin/nvim".as_ref()));
    assert!(is_nvim("nvim.exe".as_ref()));
    assert!(!is_nvim("vim".as_ref()));
    assert!(!is_nvim("nvim-qt".as_ref()));
    assert_eq!(
        socket_path(Path::new("/tmp"), 12),
        PathBuf::from("/tmp/mdgrid-12-nvim.sock")
    );
}
