#![cfg(unix)]
//! ノートを横の nvim で開くやり方(screen.editor-companion ほか)を、本物の実行ファイルを疑似端末で動かして
//! 確かめる。WezTerm と nvim は偽物を PATH の先に置く:
//!
//! - 偽の `wezterm`: 受けた引数を1行ずつ `wezterm.log` に足す。`cli split-pane … -- <cmd>` なら `<cmd>` を
//!   裏で動かし、区画の番号 42 を出す。
//! - 偽の `nvim`: 受けた引数を1行ずつ `nvim.log` に足す。`--listen <所>` なら所を作り、所が消えるまで待つ
//!   (待ち受けている nvim)。`--remote-send` なら所を消す(閉じた)。どちらでもなければ、ふつうのエディタと
//!   して画面を消して印を出し、0.5 秒で終わる。
//!
//! 横の nvim の待ち受けの所は TMPDIR の下に置くので、TMPDIR を試験ごとの一時フォルダにする。

use crate::pty;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pty::{assert_gone, TempDir, Tui, LIMIT};

const MARK: &str = "FAKE-NVIM-HERE";

struct Env {
    home: TempDir,
}

impl Env {
    fn new(tag: &str) -> Env {
        let home = TempDir::new(tag);
        for d in ["vault", "config", "state", "bin", "tmp"] {
            std::fs::create_dir_all(home.path().join(d)).unwrap();
        }
        let v = home.path().join("vault");
        std::fs::write(v.join("alpha.md"), "---\nstatus: todo\n---\nbody\n").unwrap();
        std::fs::write(v.join("beta.md"), "---\nstatus: done\n---\nbody\n").unwrap();
        let env = Env { home };
        env.script(
            "wezterm",
            &format!(
                "printf '%s\\n' \"$*\" >> '{log}'\n\
                 if [ \"$2\" = split-pane ]; then\n\
                 \x20 while [ \"$1\" != -- ]; do shift; done; shift\n\
                 \x20 \"$@\" </dev/null >/dev/null 2>&1 &\n\
                 \x20 echo 42\n\
                 fi\n",
                log = env.log("wezterm").display()
            ),
        );
        env.script(
            "nvim",
            &format!(
                "printf '%s\\n' \"$*\" >> '{log}'\n\
                 prev=''; sock=''; listen=''; send=''\n\
                 for a in \"$@\"; do\n\
                 \x20 [ \"$prev\" = --listen ] && {{ listen=1; sock=\"$a\"; }}\n\
                 \x20 [ \"$prev\" = --server ] && sock=\"$a\"\n\
                 \x20 [ \"$a\" = --remote-send ] && send=1\n\
                 \x20 prev=\"$a\"\n\
                 done\n\
                 if [ -n \"$listen\" ]; then\n\
                 \x20 : > \"$sock\"; n=0\n\
                 \x20 while [ -e \"$sock\" ] && [ $n -lt 600 ]; do sleep 0.1; n=$((n+1)); done\n\
                 \x20 exit 0\n\
                 fi\n\
                 if [ -n \"$send\" ]; then rm -f \"$sock\"; exit 0; fi\n\
                 if [ -n \"$sock\" ]; then exit 0; fi\n\
                 printf '\\033[2J\\033[H{MARK}\\n'\n\
                 sleep 0.5\n",
                log = env.log("nvim").display()
            ),
        );
        env.config("editor = \"nvim\"\neditor_open = \"companion\"\n");
        env
    }

    fn home(&self) -> &Path {
        self.home.path()
    }

    fn log(&self, name: &str) -> PathBuf {
        self.home().join(format!("{name}.log"))
    }

    fn script(&self, name: &str, body: &str) {
        let p = self.home().join("bin").join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn config(&self, body: &str) {
        let d = self.home().join("config").join("mdgrid");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("config.toml"), body).unwrap();
    }

    fn lines(&self, name: &str) -> Vec<String> {
        std::fs::read_to_string(self.log(name))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// `name` のログの行が条件を満たすまで待つ(上限 10 秒)。
    fn wait_log(&self, name: &str, t: &Tui, cond: impl Fn(&[String]) -> bool) -> Vec<String> {
        let start = Instant::now();
        loop {
            let l = self.lines(name);
            if cond(&l) {
                return l;
            }
            assert!(
                start.elapsed() <= LIMIT,
                "{name} のログが期待にならない: {l:?}\n画面:\n{}",
                t.screen()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// 起動して表が出るまで待つ。`mux` なら WezTerm の区画 7 の中で動いていることにする。
    fn open(&self, mux: bool) -> Tui {
        let path = format!(
            "{}:{}",
            self.home().join("bin").display(),
            std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into())
        );
        let tmp = self.home().join("tmp");
        let mut vars = vec![("PATH", path.as_str()), ("TMPDIR", tmp.to_str().unwrap())];
        if mux {
            vars.push(("WEZTERM_PANE", "7"));
        }
        let vault = self.home().join("vault");
        let t = Tui::spawn(&[vault.to_str().unwrap()], self.home(), &vars);
        t.wait_for("alpha");
        t.wait_for("beta");
        t
    }

    /// 横の nvim の待ち受けの所(起動したときの分け方の命令から取る)。
    fn socket(&self, t: &Tui) -> PathBuf {
        let l = self.wait_log("wezterm", t, |l| l.iter().any(|x| x.contains("--listen")));
        let line = l.iter().find(|x| x.contains("--listen")).unwrap();
        PathBuf::from(line.rsplit(' ').next().unwrap())
    }
}

fn splits(l: &[String]) -> usize {
    l.iter().filter(|x| x.starts_with("cli split-pane")).count()
}

fn remotes(l: &[String]) -> Vec<&String> {
    l.iter().filter(|x| x.contains(" --remote ")).collect()
}

#[test]
fn test_companion_e2e_opens_notes_in_one_nvim_beside() {
    // [stest -> req~screen.editor-companion~1] editor = "nvim"・editor_open = "companion"、WezTerm の区画の中で
    // 起動 → 右に区画が1つでき、そこで nvim が待ち受けを始め、キーは mdgrid の区画のまま。「a」で e、続けて
    // 「b」で e → 横の nvim が a.md、続けて b.md を開き、そのたびに横の区画へ移る。新しい区画は増えず、
    // mdgrid は代替画面を出ない(画面を止めない)。
    let env = Env::new("companion");
    let mut t = env.open(true);
    let sock = env.socket(&t);
    let start = env.lines("wezterm");
    assert_eq!(splits(&start), 1, "{start:?}");
    assert!(
        start[0].starts_with("cli split-pane --right --percent 50 --pane-id 7 -- nvim --listen "),
        "{start:?}"
    );
    assert!(
        start[0].ends_with("-nvim.sock") && sock.starts_with(env.home().join("tmp")),
        "{start:?}"
    );
    env.wait_log("wezterm", &t, |l| {
        l.iter().any(|x| x == "cli activate-pane --pane-id 7")
    });
    t.send("e");
    let l = env.wait_log("nvim", &t, |l| remotes(l).len() == 1);
    assert!(remotes(&l)[0].ends_with("vault/alpha.md"), "{l:?}");
    t.wait_for("横の nvim で開いた: alpha.md");
    env.wait_log("wezterm", &t, |l| {
        l.iter().any(|x| x == "cli activate-pane --pane-id 42")
    });
    t.send_settle("j");
    t.send("e");
    let l = env.wait_log("nvim", &t, |l| remotes(l).len() == 2);
    assert!(remotes(&l)[1].ends_with("vault/beta.md"), "{l:?}");
    t.wait_for("横の nvim で開いた: beta.md");
    assert_eq!(
        splits(&env.lines("wezterm")),
        1,
        "{:?}",
        env.lines("wezterm")
    );
    assert_eq!(t.alt_screen_leaves(), 0, "同じ端末でエディタを開いた");
    assert!(!t.screen().contains(MARK));
    assert_gone(t.stop());
}

#[test]
fn test_companion_e2e_restarts_after_nvim_was_closed() {
    // [stest -> req~screen.editor-companion~1] 横の区画の nvim を自分で閉じた → 「a」で e → 横の区画と nvim を
    // 立ち上げ直して a.md を開く。
    let env = Env::new("companion-again");
    let mut t = env.open(true);
    let sock = env.socket(&t);
    std::fs::remove_file(&sock).unwrap();
    t.send("e");
    env.wait_log("wezterm", &t, |l| splits(l) == 2);
    let l = env.wait_log("nvim", &t, |l| remotes(l).len() == 1);
    assert!(remotes(&l)[0].ends_with("vault/alpha.md"), "{l:?}");
    t.wait_for("横の nvim で開いた: alpha.md");
    assert_gone(t.stop());
}

#[test]
fn test_companion_e2e_closes_nvim_when_mdgrid_ends() {
    // [stest -> req~screen.editor-companion-close~1] mdgrid を q で終える → 横の nvim に :qa が送られる。
    let env = Env::new("companion-close");
    let mut t = env.open(true);
    let sock = env.socket(&t);
    t.send("e");
    env.wait_log("nvim", &t, |l| remotes(l).len() == 1);
    t.send("q");
    assert_eq!(t.wait_exit(), 0);
    let l = env.lines("nvim");
    let s = sock.display().to_string();
    assert!(
        l.iter()
            .any(|x| *x == format!("--server {s} --remote-send <C-\\><C-N>:qa<CR>")),
        "{l:?}"
    );
    assert!(!sock.exists(), "横の nvim が閉じていない");
}

#[test]
fn test_companion_e2e_falls_back_outside_wezterm_and_tmux() {
    // [stest -> req~screen.editor-open-fallback~1] editor_open = "companion" で、WezTerm でも tmux でもない端末で
    // 起動 →「a」で e → 今まで通り同じ端末で nvim が a.md を開き、戻ったら下の行に同じ端末で開いた理由が出る。
    let env = Env::new("companion-here");
    let mut t = env.open(false);
    t.send("e");
    t.wait_for(MARK);
    t.wait_for("WezTerm でも tmux でもないので、同じ端末で開いた");
    let l = env.lines("nvim");
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].ends_with("vault/alpha.md"), "{l:?}");
    assert!(env.lines("wezterm").is_empty());
    assert_gone(t.stop());
}
