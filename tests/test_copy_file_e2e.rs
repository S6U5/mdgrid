//! ノートのファイルの中身をコピーする(output.copy-file)を、本物の実行ファイルの画面(疑似端末 80×24)で
//! キーだけを送って確かめる。期待値は要求の受け入れの例から取った。

#[cfg(unix)]
mod screen {
    use crate::pty::{TempDir, Tui};

    /// 起動の直後の1打は、端末の地の色の問い合わせに吸われることがあるので、`done` まで押し直す。
    fn press_until(t: &mut Tui, key: &str, done: impl Fn(&str) -> bool) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !done(&t.screen()) && std::time::Instant::now() < end {
            t.send(key);
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
    }

    #[test]
    fn test_copy_file_on_screen() {
        // [stest -> req~output.copy-file~1] パレットを開く → `copy_file` と打って Enter → ノートの名前とコピーの知らせ → q。
        let h = TempDir::new("copy-file");
        let notes = h.path().join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        let text = "---\ntitle: 会議\n---\n本文の1行\n";
        std::fs::write(notes.join("a.md"), text).unwrap();
        let mut t = Tui::spawn(&["notes"], h.path(), &[]);
        t.wait_for("会議");
        press_until(&mut t, ":", |s| s.contains("パレット"));
        t.send("copy_file");
        t.wait_for("ファイルの中身をコピー");
        t.send("\r");
        // OS のクリップボードの道具が無い環境でも、止まらずに知らせる(output.copy-one-side-fails)。
        t.wait_until("コピーの知らせ", |s| {
            s.contains("a.md の中身") && s.contains("コピー")
        });
        assert_eq!(std::fs::read_to_string(notes.join("a.md")).unwrap(), text);
        t.send("q");
        t.wait_exit();
    }
}
