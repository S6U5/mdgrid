//! screen.editor-open-mode: ノートをエディタで開くやり方(設定の `editor_open`)。`here` は今まで通り
//! (external.rs の `open_editor` が端末を戻して待つ)。ほかのやり方は、mdgrid の画面を止めずに、外の道具に
//! 開くよう頼むだけで戻る:
//! - `companion`(screen.editor-companion): WezTerm か tmux の右の区画に nvim を1つ待ち受けさせ
//!   (`--listen`)、`--server … --remote` でノートを渡して、その区画へ移る。mdgrid を終えたら `:qa` を送る
//!   (screen.editor-companion-close)。
//! - `remote`(screen.editor-remote): mdgrid を動かしている nvim(`$NVIM`)の新しいタブで開く。
//! - `split`(screen.editor-split): 開くたびに右に新しい区画を作り、そこでエディタを起動する。
//!
//! できないときは理由を返し、呼ぶ側が `here` で開く(screen.editor-open-fallback)。保存した中身は、外の変更と
//! 同じく poll が読み直す(base-view.watch)。外の道具の呼び方は引数の並びを作る関数に分け、試験で確かめる。

use mdgrid::config::EditorOpen;
use mdgrid::i18n::Msg;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 区画を作れる端末の道具。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mux {
    /// WezTerm(`$WEZTERM_PANE` は mdgrid の区画の番号)。
    Wezterm { pane: String },
    /// tmux(`$TMUX`)。
    Tmux,
}

/// 環境から区画を作れる道具を見つける(WezTerm を先に見る)。どちらでもなければ None。
pub fn detect_mux(env: &dyn Fn(&str) -> Option<String>) -> Option<Mux> {
    if let Some(pane) = env("WEZTERM_PANE").filter(|p| !p.trim().is_empty()) {
        return Some(Mux::Wezterm { pane });
    }
    env("TMUX")
        .filter(|t| !t.trim().is_empty())
        .map(|_| Mux::Tmux)
}

/// エディタの道具が nvim か(ファイルの名前が `nvim`。Windows の `nvim.exe` も)。
pub fn is_nvim(program: &OsStr) -> bool {
    Path::new(program)
        .file_stem()
        .is_some_and(|s| s.eq_ignore_ascii_case("nvim"))
}

fn os(s: &str) -> OsString {
    OsString::from(s)
}

/// tbd~screen.editor-pane-shape: 右に、幅の半分で区画を作って `cmd` を動かす命令。WezTerm は作った区画の
/// 番号を、tmux は `-P -F` で区画の id を標準出力に出す。tmux の `-d` はキーを mdgrid の区画に残す。
pub fn split_argv(mux: &Mux, cmd: &[OsString], keep_focus: bool) -> Vec<OsString> {
    let mut v: Vec<OsString> = match mux {
        Mux::Wezterm { pane } => [
            "wezterm",
            "cli",
            "split-pane",
            "--right",
            "--percent",
            "50",
            "--pane-id",
        ]
        .iter()
        .map(|s| os(s))
        .chain([os(pane), os("--")])
        .collect(),
        Mux::Tmux => {
            let mut v = vec![os("tmux"), os("split-window"), os("-h")];
            if keep_focus {
                v.push(os("-d"));
            }
            v.extend(["-P", "-F", "#{pane_id}"].iter().map(|s| os(s)));
            v
        }
    };
    v.extend(cmd.iter().cloned());
    v
}

/// その区画へ移る命令。
pub fn focus_argv(mux: &Mux, pane: &str) -> Vec<OsString> {
    match mux {
        Mux::Wezterm { .. } => ["wezterm", "cli", "activate-pane", "--pane-id", pane]
            .iter()
            .map(|s| os(s))
            .collect(),
        Mux::Tmux => ["tmux", "select-pane", "-t", pane]
            .iter()
            .map(|s| os(s))
            .collect(),
    }
}

/// 待ち受けている nvim に、ノートを開かせる命令(`tab` なら新しいタブで)。
pub fn remote_argv(nvim: &OsStr, addr: &OsStr, tab: bool, path: &Path) -> Vec<OsString> {
    vec![
        nvim.to_owned(),
        os("--server"),
        addr.to_owned(),
        os(if tab { "--remote-tab" } else { "--remote" }),
        path.as_os_str().to_owned(),
    ]
}

/// screen.editor-companion-close: 待ち受けている nvim に、全部を閉じるよう送る命令。`:qa` は保存していない
/// バッファがあれば閉じないので、変更を捨てない。
pub fn quit_argv(nvim: &OsStr, addr: &OsStr) -> Vec<OsString> {
    vec![
        nvim.to_owned(),
        os("--server"),
        addr.to_owned(),
        os("--remote-send"),
        os("<C-\\><C-N>:qa<CR>"),
    ]
}

/// tbd~screen.editor-companion-socket: 横の nvim の待ち受けの所。macOS の上限(104 バイトほど)に収まるよう短く。
pub fn socket_path(dir: &Path, pid: u32) -> PathBuf {
    dir.join(format!("mdgrid-{pid}-nvim.sock"))
}

/// 外の道具を動かす口(試験で差し替える)。成功なら標準出力、失敗なら理由。
pub type Run<'a> = dyn FnMut(&[OsString]) -> Result<String, String> + 'a;

/// 横の nvim の待ち受けの所と、環境と、待つ上限(試験で差し替える)。
pub struct Ctx<'a> {
    pub sock: &'a Path,
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// 立ち上げたばかりの nvim の待ち受けを待つ上限。
    pub wait: Duration,
}

/// 横の nvim。
#[derive(Debug, Clone)]
pub struct Companion {
    mux: Mux,
    pane: String,
    sock: PathBuf,
    nvim: OsString,
}

/// 開いた結果。
#[derive(Debug, PartialEq, Eq)]
pub enum Opened {
    /// 外の道具で開いた(下の行に出す文)。
    Sent(String),
    /// このやり方では開けなかったので、同じ端末で開く(理由。`here` なら None)。
    Here(Option<String>),
}

/// エディタの値を単語に分ける(空なら既定のエディタ)。最後にノートのパスは足さない。
fn editor_words(editor: &str) -> Result<Vec<OsString>, String> {
    let mut v: Vec<OsString> = super::external::split_words(editor)?
        .into_iter()
        .map(OsString::from)
        .collect();
    if v.is_empty() {
        v.push(mdgrid::config::DEFAULT_EDITOR.into());
    }
    Ok(v)
}

/// 横の nvim を立ち上げる(screen.editor-companion)。立ち上げたら mdgrid の区画にキーを戻す。
pub fn start(
    editor: &str,
    sock: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    run: &mut Run<'_>,
) -> Result<Companion, String> {
    let words = editor_words(editor)?;
    if !is_nvim(&words[0]) {
        return Err(Msg::EditorWhyNotNvim.text().into());
    }
    let mux = detect_mux(env).ok_or_else(|| Msg::EditorWhyNoMux.text().to_string())?;
    let _ = std::fs::remove_file(sock);
    let mut cmd = words.clone();
    cmd.push(os("--listen"));
    cmd.push(sock.as_os_str().to_owned());
    let out = run(&split_argv(&mux, &cmd, true)).map_err(|e| Msg::EditorWhyPane.fill(&[&e]))?;
    let pane = out.trim().to_string();
    if let Mux::Wezterm { pane: own } = &mux {
        // WezTerm は作った区画にキーを移すので、mdgrid の区画に戻す。
        let _ = run(&focus_argv(&mux, own));
    }
    Ok(Companion {
        mux,
        pane,
        sock: sock.to_path_buf(),
        nvim: words[0].clone(),
    })
}

/// 待ち受けの所ができるまで待つ(立ち上げたばかりの nvim。上限 `limit`)。
fn wait_socket(sock: &Path, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    while !sock.exists() {
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// 横の nvim にノートを渡して、その区画へ移る。待ち受けが無い・渡せないときは1回だけ立ち上げ直す。
fn send_companion(
    state: &mut Option<Companion>,
    editor: &str,
    path: &Path,
    ctx: &Ctx<'_>,
    run: &mut Run<'_>,
) -> Result<(), String> {
    for attempt in 0..2 {
        let c = match state.take() {
            Some(c) if attempt == 0 && c.sock.exists() => c,
            _ => start(editor, ctx.sock, ctx.env, run)?,
        };
        if !wait_socket(&c.sock, ctx.wait) {
            if attempt == 1 {
                return Err(Msg::EditorWhySend.fill(&[&c.sock.display()]));
            }
            continue;
        }
        match run(&remote_argv(&c.nvim, c.sock.as_os_str(), false, path)) {
            Ok(_) => {
                let _ = run(&focus_argv(&c.mux, &c.pane));
                *state = Some(c);
                return Ok(());
            }
            Err(e) if attempt == 1 => return Err(Msg::EditorWhySend.fill(&[&e])),
            Err(_) => {}
        }
    }
    Err(Msg::EditorWhySend.text().into())
}

/// `mode` のやり方でノートを開く。`state` は横の nvim。
pub fn open_with(
    mode: EditorOpen,
    state: &mut Option<Companion>,
    editor: &str,
    path: &Path,
    ctx: &Ctx<'_>,
    run: &mut Run<'_>,
) -> Opened {
    let env = ctx.env;
    let label = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    // 値の誤りは、同じ端末で開く道が理由を出す。
    let Ok(words) = editor_words(editor) else {
        return Opened::Here(None);
    };
    let result = match mode {
        EditorOpen::Here => return Opened::Here(None),
        EditorOpen::Companion => send_companion(state, editor, path, ctx, run)
            .map(|()| Msg::EditorSentCompanion.fill(&[&label])),
        EditorOpen::Remote => match env("NVIM").filter(|a| !a.trim().is_empty()) {
            None => Err(Msg::EditorWhyNoParent.text().into()),
            Some(_) if !is_nvim(&words[0]) => Err(Msg::EditorWhyNotNvim.text().into()),
            Some(addr) => run(&remote_argv(&words[0], OsStr::new(&addr), true, path))
                .map(|_| Msg::EditorSentRemote.fill(&[&label]))
                .map_err(|e| Msg::EditorWhySend.fill(&[&e])),
        },
        EditorOpen::Split => match detect_mux(env) {
            None => Err(Msg::EditorWhyNoMux.text().into()),
            Some(mux) => {
                let mut cmd = words;
                cmd.push(path.as_os_str().to_owned());
                run(&split_argv(&mux, &cmd, false))
                    .map(|_| Msg::EditorSentSplit.fill(&[&label]))
                    .map_err(|e| Msg::EditorWhyPane.fill(&[&e]))
            }
        },
    };
    match result {
        Ok(msg) => Opened::Sent(msg),
        Err(why) => Opened::Here(Some(why)),
    }
}

/// 外の道具を動かす(入力はつながない。上限を過ぎたら止める)。0 で終われば標準出力、ほかは理由。
pub fn run_tool(argv: &[OsString]) -> Result<String, String> {
    const LIMIT: Duration = Duration::from_secs(5);
    let Some((prog, args)) = argv.split_first() else {
        return Err(String::new());
    };
    let mut child = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", prog.to_string_lossy()))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < LIMIT => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{}: timed out", prog.to_string_lossy()));
            }
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("{}: {e}", prog.to_string_lossy()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty());
        Err(last.map_or_else(|| out.status.to_string(), |l| l.trim().to_string()))
    }
}

/// この起動の横の nvim(表を移っても同じものを使う。終わりに `shutdown` で閉じる)。
static COMPANION: Mutex<Option<Companion>> = Mutex::new(None);

fn companion() -> std::sync::MutexGuard<'static, Option<Companion>> {
    COMPANION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn env_var(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

/// この起動の横の nvim の待ち受けの所。
fn own_socket() -> PathBuf {
    socket_path(&std::env::temp_dir(), std::process::id())
}

/// screen.editor-companion: 起動したときに横の nvim を立ち上げておく(できなければ何もしない。最初の `e` が
/// 立ち上げ直して理由を出す)。
pub fn start_companion(editor: &str) {
    let mut st = companion();
    if st.is_none() {
        *st = start(editor, &own_socket(), &env_var, &mut run_tool).ok();
    }
}

/// `mode` のやり方でノートを開く(本物の環境と道具で)。
pub fn open(mode: EditorOpen, editor: &str, path: &Path) -> Opened {
    if mode == EditorOpen::Here {
        return Opened::Here(None);
    }
    let mut st = companion();
    let sock = own_socket();
    let ctx = Ctx {
        sock: &sock,
        env: &env_var,
        wait: Duration::from_secs(3),
    };
    open_with(mode, &mut st, editor, path, &ctx, &mut run_tool)
}

/// screen.editor-companion-close: mdgrid を終えるときに、横の nvim に閉じるよう送る。
pub fn shutdown() {
    if let Some(c) = companion().take() {
        let _ = run_tool(&quit_argv(&c.nvim, c.sock.as_os_str()));
    }
}
