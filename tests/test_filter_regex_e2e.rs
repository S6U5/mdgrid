//! 絞り込みを積み重ねて戻す(navigation.filter-stack)と、正規表現で置き換える(cell-edit.regex-replace)を、
//! 本物の実行ファイルの画面(疑似端末 80×24)でキーだけを送って確かめる。期待値は要求の受け入れの例から取った。

#[cfg(unix)]
mod screen {
    use crate::pty::{wait_file, TempDir, Tui};

    /// notes に4つのノートを置く(会議の準備 todo・会議の記録 done・買い物 todo・掃除 done)。
    fn home(tag: &str) -> TempDir {
        let h = TempDir::new(tag);
        let notes = h.path().join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        for (n, status) in [
            ("会議の準備", "todo"),
            ("会議の記録", "done"),
            ("買い物", "todo"),
            ("掃除", "done"),
        ] {
            std::fs::write(
                notes.join(format!("{n}.md")),
                format!("---\nstatus: {status}\n---\n"),
            )
            .unwrap();
        }
        h
    }

    /// 起動の直後の1打は、端末の地の色の問い合わせに吸われることがあるので、`done` まで押し直す。
    fn press_until(t: &mut Tui, key: &str, done: impl Fn(&str) -> bool) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !done(&t.screen()) && std::time::Instant::now() < end {
            t.send(key);
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
    }

    #[test]
    fn test_filter_stack_on_screen() {
        // [stest -> req~navigation.filter-stack~2] `\` で「会議」→ `,` で todo → Ctrl+o で「会議」の2行 → Ctrl+o で4行 → q。
        let h = home("filter-stack");
        let mut t = Tui::spawn(&["notes"], h.path(), &[]);
        t.wait_for("買い物");
        press_until(&mut t, "\\", |s| s.contains("検索: "));
        t.send("会議\r");
        t.wait_until("会議で絞る", |s| {
            !s.contains("買い物") && s.contains("会議の記録")
        });
        // 選んでいる行は 会議の準備(todo)。status の列で `,`。
        t.send(",");
        t.wait_until("todo で絞る", |s| {
            !s.contains("会議の記録") && s.contains("会議の準備")
        });
        t.send("\x0f");
        t.wait_until("1段戻る", |s| {
            s.contains("会議の記録") && !s.contains("買い物")
        });
        t.send("\x0f");
        t.wait_until("もう1段戻る", |s| {
            s.contains("買い物") && s.contains("掃除")
        });
        let s = t.screen();
        assert!(s.contains("絞り込みを1段戻した(あと 0 段)"), "{s}");
        t.send("q");
        t.wait_exit();
    }

    #[test]
    fn test_regex_replace_on_screen() {
        // [stest -> req~cell-edit.regex-replace~2] パレットの「正規表現で置き換える」で `do(ne)?` を `済$1` に → 保存で書く → q。
        let h = home("regex-replace");
        let mut t = Tui::spawn(&["notes"], h.path(), &[]);
        t.wait_for("買い物");
        press_until(&mut t, ":", |s| s.contains("パレット"));
        t.send("regex_replace\r");
        t.wait_for("置き換える正規表現");
        t.send("^todo$\r");
        t.wait_for("を置き換える文字");
        t.send("未着手\r");
        // 選んでいなければ今の行(会議の準備)だけ。
        t.wait_until("置き換えた", |s| {
            s.contains("1 行で置き換えた") && s.contains("未着手")
        });
        t.send("\x13");
        t.wait_for("保存");
        t.send("\r");
        let text = wait_file(&h.path().join("notes/会議の準備.md"), &t, |s| {
            s.contains("未着手")
        });
        assert_eq!(text, "---\nstatus: 未着手\n---\n");
        let other = std::fs::read_to_string(h.path().join("notes/買い物.md")).unwrap();
        assert_eq!(other, "---\nstatus: todo\n---\n");
        t.send("q");
        t.wait_exit();
    }
}
