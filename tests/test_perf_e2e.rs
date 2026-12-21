#![cfg(unix)]
//! 性能の計測(workspace.switch-keep・`tbd~switch-time-target`)。合否は決めず、時間を出すだけなので、ふだんの
//! `cargo test` では走らない(`#[ignore]`)。手で回す:
//!
//! ```sh
//! cargo test --release --test all perf_ -- --ignored --nocapture
//! MDGRID_PERF_NOTES=500 cargo test --release --test all perf_ -- --ignored --nocapture
//! ```
//!
//! 見本: ノートが `MDGRID_PERF_NOTES` 件(既定 2000)の表のワークスペース work と 趣味。疑似端末の画面に
//! 移った先の表が出るまでの時間を測る。疑似端末と画面の読み取りを挟むので、本物の端末より少し長く出る。

use crate::pty;

use pty::{TempDir, Tui};
use std::time::{Duration, Instant};

fn notes() -> usize {
    std::env::var("MDGRID_PERF_NOTES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000)
}

fn home(n: usize) -> TempDir {
    let h = TempDir::new("perf");
    let p = h.path();
    for (dir, kind) in [("work/tasks", "todo"), ("hobby/books", "read")] {
        std::fs::create_dir_all(p.join(dir)).unwrap();
        for i in 0..n {
            std::fs::write(
                p.join(dir).join(format!("n{i:05}.md")),
                format!(
                    "---\nstatus: {kind}\ndue: 2026-12-{:02}\nestimate: {}\ntags:\n  - a{}\n---\n\n本文\n",
                    i % 28 + 1,
                    i % 40,
                    i % 7
                ),
            )
            .unwrap();
        }
    }
    std::fs::create_dir_all(p.join("config/mdgrid")).unwrap();
    std::fs::create_dir_all(p.join("state")).unwrap();
    std::fs::write(
        p.join("config/mdgrid/workspaces.toml"),
        format!(
            "favorites = [\"work\", \"趣味\"]\n\n[[workspace]]\nname = \"work\"\n\n[[workspace.table]]\nname = \"tasks\"\npath = \"{}\"\n\n\
             [[workspace]]\nname = \"趣味\"\n\n[[workspace.table]]\nname = \"books\"\npath = \"{}\"\n",
            p.join("work/tasks").display(),
            p.join("hobby/books").display()
        ),
    )
    .unwrap();
    h
}

/// 画面が条件を満たすまでの時間(細かく見る。上限 30 秒)。
fn time_until(t: &Tui, cond: impl Fn(&str) -> bool) -> Duration {
    let start = Instant::now();
    loop {
        if cond(&t.screen()) {
            return start.elapsed();
        }
        assert!(start.elapsed() < Duration::from_secs(30), "{}", t.screen());
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn ms(d: Duration) -> String {
    format!("{:.0}ms", d.as_secs_f64() * 1000.0)
}

#[test]
#[ignore = "時間を測るだけ(手で回す)"]
fn perf_switch_between_workspaces() {
    // [no-req: 時間を出すだけの計測。合否は決めない(tbd~switch-time-target)]
    let n = notes();
    let h = home(n);
    let rows = format!("{n}行");
    let start = Instant::now();
    let mut t = Tui::spawn(&["-w", "work"], h.path(), &[]);
    t.wait_until("work の表", |s| s.contains(&rows) && s.contains("todo"));
    println!("ノート {n} 件。起動: {}", ms(start.elapsed()));
    std::thread::sleep(Duration::from_millis(300));
    for round in 1..=3 {
        for (key, want, other) in [("2", "read", "todo"), ("1", "todo", "read")] {
            t.send("W");
            t.wait_for("2 趣味");
            t.send(key);
            let d = time_until(&t, |s| {
                s.contains(&rows) && s.contains(want) && !s.contains(other)
            });
            println!("{round} 回目の切り替え({key}): {}", ms(d));
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}

#[test]
#[ignore = "時間を測るだけ(手で回す)"]
fn perf_editor_handoff() {
    // [no-req: 時間を出すだけの計測。合否は決めない]
    let n = notes();
    let h = home(n);
    let log = h.path().join("editor.log");
    let editor = h.path().join("ed.sh");
    std::fs::write(
        &editor,
        format!("#!/bin/sh\nprintf x >> '{}'\n", log.display()),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        h.path().join("config/mdgrid/config.toml"),
        format!("editor = \"{}\"\n", editor.display()),
    )
    .unwrap();
    let rows = format!("{n}行");
    let mut t = Tui::spawn(&["-w", "work"], h.path(), &[]);
    t.wait_until("work の表", |s| s.contains(&rows));
    std::thread::sleep(Duration::from_millis(300));
    for round in 1..=3 {
        let before = std::fs::read(&log).map_or(0, |b| b.len());
        let start = Instant::now();
        t.send("e");
        while std::fs::read(&log).map_or(0, |b| b.len()) == before {
            assert!(start.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(1));
        }
        let started = start.elapsed();
        let back = time_until(&t, |s| s.contains("戻"));
        println!(
            "{round} 回目: e からエディタの起動まで {}、画面に戻るまで {}",
            ms(started),
            ms(start.elapsed().max(back))
        );
        std::thread::sleep(Duration::from_millis(500));
    }
}
