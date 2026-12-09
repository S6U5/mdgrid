//! $EDITOR(SR-8)とコピー(OUT-1)の試験。
use super::external::{
    base64, editor_argv, osc52_seqs, pipe_to, split_words, Memory, MemoryLog, OSC52_MAX,
};
use super::keymap::Mode;
use super::test_screen::*;
use ratatui::crossterm::event::KeyCode;
use std::cell::RefCell;
use std::ffi::OsString;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard};

/// エディタを起こす試験(親で SIGINT・SIGQUIT を無視する)を互いに並べず走らせる錠。
/// 無視の数え方の試験が「全部落とすと元に戻る」を他の試験の無視に邪魔されずに確かめるため。
pub(super) static EDITOR_LOCK: Mutex<()> = Mutex::new(());

pub(super) fn editor_lock() -> MutexGuard<'static, ()> {
    EDITOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn test_sr_8_editor_argv_split() {
    // [utest -> req~screen.editor-no-shell~1, req~screen.editor-path-one-arg~1] 引数つきの EDITOR は空白で分け、ノートのパスは(空白を含んでも)1つの引数。シェルは通さない。
    let p = Path::new("/tmp/my notes/a b.md");
    assert_eq!(
        editor_argv("code -w", p).unwrap(),
        vec![
            OsString::from("code"),
            OsString::from("-w"),
            OsString::from("/tmp/my notes/a b.md")
        ]
    );
    assert_eq!(
        editor_argv("  vim  ", p).unwrap(),
        vec![
            OsString::from("vim"),
            OsString::from("/tmp/my notes/a b.md")
        ]
    );
    assert_eq!(
        editor_argv("", p).unwrap()[0],
        OsString::from(mdgrid::config::DEFAULT_EDITOR)
    );
    // シェルの記号もそのまま1つの語(展開しない)。
    assert_eq!(
        editor_argv("ed $HOME;", p).unwrap()[1],
        OsString::from("$HOME;")
    );
}

#[test]
fn test_sr_8_editor_quotes_and_escapes() {
    // [utest -> req~screen.editor-no-shell~1, req~screen.editor-path-one-arg~1] 空白を含むエディタのパスは引用符か `\` で書ける(POSIX の単語分けの一部。シェルは通さない)。
    let p = Path::new("/n/a b.md");
    let want = vec![
        OsString::from("/Applications/My Editor"),
        OsString::from("-w"),
        OsString::from("/n/a b.md"),
    ];
    assert_eq!(
        editor_argv("\"/Applications/My Editor\" -w", p).unwrap(),
        want
    );
    assert_eq!(
        editor_argv("'/Applications/My Editor' -w", p).unwrap(),
        want
    );
    assert_eq!(
        editor_argv("/Applications/My\\ Editor -w", p).unwrap(),
        want
    );
    // 語の途中の引用符はつながる。'…' の中の \ はそのまま、"…" の中は \" と \\ だけ効く。
    assert_eq!(split_words("a'b c'd").unwrap(), vec!["ab cd"]);
    assert_eq!(split_words("'a\\b'").unwrap(), vec!["a\\b"]);
    assert_eq!(
        split_words("\"a\\\"b\\\\c\\d\"").unwrap(),
        vec!["a\"b\\c\\d"]
    );
    // 空の引用符は空の引数。
    assert_eq!(split_words("x '' y").unwrap(), vec!["x", "", "y"]);
    // 閉じていない引用符は誤り(起動しない)。
    assert!(split_words("'abc").is_err());
    assert!(split_words("\"abc").is_err());
    let (_t, mut a) = make("sr8q", &[("a.md", "---\ns: 1\n---\n")]);
    ch(&mut a, 'e');
    let mut called = false;
    a.open_editor("'vim", &mut |_| {
        called = true;
        Ok(())
    });
    assert!(!called);
    assert!(a
        .message
        .as_deref()
        .unwrap()
        .contains("エディタの設定を読めない"));
}

/// EDITOR にする小さなシェルスクリプト: 渡されたパスのノートを書き換え、受け取った引数の数を記録する。
#[cfg(unix)]
fn script(tmp: &Tmp) -> String {
    let path = tmp.0.join("ed.sh");
    std::fs::write(
        &path,
        "#!/bin/sh\necho \"$#\" > \"$(dirname \"$1\")/../argc\"\nprintf -- '---\\nstatus: 外で直した\\n---\\n' > \"$1\"\n",
    )
    .unwrap();
    format!("/bin/sh {}", path.display())
}

#[cfg(unix)]
#[test]
fn test_sr_8_editor_reload() {
    // [utest -> req~screen.editor-reload~1, req~screen.editor-path-one-arg~1] `e` で選んだ行のノートを開く → 戻ると読み直して行が新しい値になる。
    // パスに空白を含むノートでも、パスは1つの引数で届く。
    let _lock = editor_lock();
    let (t, mut a) = make(
        "sr8",
        &[
            ("my note.md", "---\nstatus: 前\n---\n"),
            ("z.md", "---\nstatus: z\n---\n"),
        ],
    );
    assert_eq!(a.src.label(&a.rows[0]), "my note.md");
    ch(&mut a, 'e');
    assert!(a.wants_editor());
    let mut calls = Vec::new();
    a.open_editor(&script(&t), &mut |leave| {
        calls.push(leave);
        Ok(())
    });
    // 端末を戻してから起動し、戻ったら画面に戻す。
    assert_eq!(calls, vec![true, false]);
    assert!(!a.wants_editor());
    assert_eq!(
        std::fs::read_to_string(t.0.join("argc")).unwrap().trim(),
        "1"
    );
    let row = a.rows[0].clone();
    let v = a.src.get(&row, "status").value;
    assert_eq!(v, Some(mdgrid::source::Value::Str("外で直した".into())));
    assert!(a.message.as_deref().unwrap().contains("エディタから戻った"));
    assert_eq!(a.mode, Mode::Table);
}

#[cfg(unix)]
#[test]
fn test_sr_8_editor_with_pending_saves_first() {
    // [utest -> req~screen.editor-open~1, req~screen.editor-choice~2, req~screen.editor-save-first~1] ためた変更のある行をエディタで開く → 開く前にそのノートを書くので、エディタが書き換えて戻っても「外で変更」の印は付かず、ためた変更も残らない。
    let _lock = editor_lock();
    let (t, mut a) = make("sr8b", &[("a.md", "---\nstatus: 前\ntitle: t\n---\n")]);
    col_named(&mut a, "status");
    press(&mut a, KeyCode::Backspace);
    assert_eq!(a.changes.count(), 1);
    ch(&mut a, 'e');
    a.open_editor(&script(&t), &mut |_| Ok(()));
    let row = a.rows[0].clone();
    assert!(!a.changes.external(&row));
    assert_eq!(a.changes.count(), 0);
}

/// EDITOR にする小さなシェルスクリプト: 開いたときのノートを `seen` に写し、本文に1行足す。
#[cfg(unix)]
fn appending(tmp: &Tmp) -> String {
    let path = tmp.0.join("append.sh");
    std::fs::write(
        &path,
        "#!/bin/sh\ncp \"$1\" \"$(dirname \"$1\")/../seen\"\nprintf '足した行\\n' >> \"$1\"\n",
    )
    .unwrap();
    format!("/bin/sh {}", path.display())
}

#[cfg(unix)]
#[test]
fn test_sr_8_editor_saves_only_that_note_first() {
    // [utest -> req~screen.editor-save-first~1] a の status を done、b の status を doing にためて、a で e → エディタで本文に1行足して戻る。
    // エディタが開いたときの a.md には status: done、戻ったあとの a.md には足した行もあり、「未保存 1」(b だけ)で、a に「外で変更」の印は無い。
    // 下の行に、開く前に a を保存したことが出る。
    let _lock = editor_lock();
    let (t, mut a) = make(
        "sr8sf",
        &[
            ("a.md", "---\nstatus: todo\n---\n本文\n"),
            ("b.md", "---\nstatus: todo\n---\n"),
        ],
    );
    edit_cell(&mut a, 0, "status", "done");
    edit_cell(&mut a, 1, "status", "doing");
    assert_eq!(a.changes.count(), 2);
    a.row = 0;
    let row = a.rows[0].clone();
    assert!(a.src.label(&row).starts_with('a'));
    ch(&mut a, 'e');
    a.open_editor(&appending(&t), &mut |_| Ok(()));
    let seen = std::fs::read_to_string(t.0.join("seen")).expect("エディタが開かなかった");
    assert_eq!(seen, "---\nstatus: done\n---\n本文\n");
    assert_eq!(read(&t, "a.md"), "---\nstatus: done\n---\n本文\n足した行\n");
    assert_eq!(read(&t, "b.md"), "---\nstatus: todo\n---\n");
    assert_eq!(a.changes.count(), 1);
    assert!(!a.changes.external(&row));
    let m = a.message.clone().unwrap_or_default();
    assert!(
        m.contains("開く前に") && m.contains("a.md") && m.contains("保存"),
        "{m}"
    );
}

#[cfg(unix)]
#[test]
fn test_sr_8_editor_does_not_open_when_the_note_changed_outside() {
    // [utest -> req~screen.editor-save-first~1] a の status をためたまま外の道具で a の title を直す → a で e → エディタは開かず、
    // ためた変更は残り、外で変わったので保存(Ctrl+S)で決めてから開くよう下の行に出す。
    let _lock = editor_lock();
    let (t, mut a) = make("sr8sfx", &[("a.md", "---\ntitle: a\nstatus: todo\n---\n")]);
    edit_cell(&mut a, 0, "status", "done");
    edit_outside(&t, "a.md", "---\ntitle: 外で直した\nstatus: todo\n---\n");
    a.poll();
    a.row = 0;
    ch(&mut a, 'e');
    let mut called = false;
    a.open_editor(&appending(&t), &mut |_| {
        called = true;
        Ok(())
    });
    assert!(!called, "エディタを開いた");
    assert!(!t.0.join("seen").exists());
    assert_eq!(a.changes.count(), 1);
    assert_eq!(
        read(&t, "a.md"),
        "---\ntitle: 外で直した\nstatus: todo\n---\n"
    );
    let m = a.message.clone().unwrap_or_default();
    assert!(m.contains("外で変わった") && m.contains("^S"), "{m}");
}

#[test]
fn test_wb_11_external_change_keeps_pending_and_shows_outside_value() {
    // [utest -> req~write-back.external-keep-pending~2] status をためたまま外で title を直す → 表の title は外で直した値になり、status のためた値と「未保存 1」は残る。
    let (t, mut a) = make(
        "wb11kp",
        &[("a.md", "---\ntitle: a\nstatus: todo\n---\nbody\n")],
    );
    edit_cell(&mut a, 0, "status", "done");
    edit_outside(
        &t,
        "a.md",
        "---\ntitle: 外で直した\nstatus: todo\n---\nbody\n",
    );
    a.poll();
    let row = a.rows[0].clone();
    assert_eq!(
        a.src.get(&row, "title").value,
        Some(mdgrid::source::Value::Str("外で直した".into()))
    );
    assert_eq!(
        a.changes.pending(&row, "status"),
        Some(&mdgrid::source::NewValue::Str("done".into()))
    );
    assert_eq!(a.changes.count(), 1);
    let s = screen(&a);
    assert!(s.contains("外で直した") && s.contains("未保存 1"), "{s}");
}

#[test]
fn test_sr_8_editor_missing_program() {
    // [utest -> req~screen.editor-fallback~1] 起動できなければ止まらずに知らせる。端末は戻す。
    let _lock = editor_lock();
    let (_t, mut a) = make("sr8c", &[("a.md", "---\ns: 1\n---\n")]);
    ch(&mut a, 'e');
    let mut calls = Vec::new();
    a.open_editor("/nonexistent/mdgrid-editor -w", &mut |l| {
        calls.push(l);
        Ok(())
    });
    assert_eq!(calls, vec![true, false]);
    assert!(a
        .message
        .as_deref()
        .unwrap()
        .contains("エディタを起動できない"));
}

#[test]
fn test_out_1_base64_and_osc52() {
    // [utest -> req~output.copy-both-targets~1] base64 は標準の字母と `=` の埋め。OSC 52 は ESC ] 52 ; c ; <base64> BEL。
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    assert_eq!(base64("あ".as_bytes()), "44GC");
    assert_eq!(
        osc52_seqs("a\tb", false).unwrap(),
        vec![b"\x1b]52;c;YQli\x07".to_vec()]
    );
}

#[test]
fn test_out_1_osc52_tmux_and_limit() {
    // [utest -> req~output.copy-tsv~2, req~output.copy-both-targets~1, req~output.copy-one-side-fails~1] tmux の中では DCS のパススルーでも送る(中の ESC は2重)。
    let seqs = osc52_seqs("a\tb", true).unwrap();
    assert_eq!(seqs.len(), 2);
    assert_eq!(seqs[0], b"\x1b]52;c;YQli\x07".to_vec());
    assert_eq!(seqs[1], b"\x1bPtmux;\x1b\x1b]52;c;YQli\x07\x1b\\".to_vec());
    // base64 が上限を超えたら送らず、理由を返す。メッセージ行で知らせ、OS のクリップボードには送る。
    let big = "x".repeat(OSC52_MAX / 4 * 3 + 3);
    assert!(osc52_seqs(&big, false).unwrap_err().contains("長すぎる"));
    assert!(osc52_seqs(&"x".repeat(OSC52_MAX / 4 * 3), false).is_ok());
    let (_t, mut a) = make("out1l", &[("a.md", &format!("---\nt: {big}\n---\n"))]);
    let log = memory(&mut a, false);
    ch(&mut a, 'y');
    assert!(log.borrow().osc.is_empty());
    assert_eq!(log.borrow().system.len(), 1);
    let m = a.message.clone().unwrap();
    assert!(
        m.contains("OS のクリップボードだけ") && m.contains("長すぎる"),
        "{m}"
    );
}

#[cfg(unix)]
#[test]
fn test_out_1_clipboard_command_hang_times_out() {
    // [utest -> req~output.copy-one-side-fails~1] 標準入力を読まずに止まるコマンドでも、画面を固めずに打ち切って知らせる(64KB を超える文字)。
    let big = "x".repeat(300_000);
    let start = std::time::Instant::now();
    let e = pipe_to("sleep", &["5"], &big, std::time::Duration::from_millis(300)).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
    assert!(e.to_string().contains("応答しない"));
    assert!(start.elapsed() < std::time::Duration::from_secs(3));
    // 読まずにすぐ終わるコマンドは、書き込みの失敗を返す(子は wait 済み)。
    let e = pipe_to("true", &[], &big, std::time::Duration::from_secs(2)).unwrap_err();
    assert!(e.to_string().contains("渡せない"), "{e}");
    // 読んで終わるコマンドは成功。
    pipe_to("cat", &[], &big, std::time::Duration::from_secs(5)).unwrap();
}

fn memory(a: &mut super::App, fail_system: bool) -> Rc<RefCell<MemoryLog>> {
    let log = Rc::new(RefCell::new(MemoryLog {
        fail_system,
        ..Default::default()
    }));
    a.clipboard = Box::new(Memory(log.clone()));
    log
}

const NOTES: &[(&str, &str)] = &[
    ("a.md", "---\ntitle: 会議\nstatus: 進行中\n---\n"),
    ("b.md", "---\ntitle: 買い物\tリスト\nstatus: 完了\n---\n"),
];

#[test]
fn test_out_1_copy_cell_and_row() {
    // [utest -> req~output.copy-tsv~2] `y` と Ctrl+C は選んだセルの値だけを、OSC 52 と OS のクリップボードの両方へ。
    let (_t, mut a) = make("out1", NOTES);
    let log = memory(&mut a, false);
    col_named(&mut a, "status");
    ch(&mut a, 'y');
    {
        let l = log.borrow();
        assert_eq!(l.system, vec!["進行中".to_string()]);
        let want = format!("\x1b]52;c;{}\x07", base64("進行中".as_bytes()));
        assert_eq!(l.osc, vec![want.into_bytes()]);
    }
    assert!(a.message.as_deref().unwrap().contains("コピーした"));
    ctrl(&mut a, 'c');
    assert_eq!(log.borrow().system.len(), 2);
    // `Y` は行を見出しの行 + 値の行で。値の中のタブは空白にする。ためた変更はその値。
    press(&mut a, KeyCode::Down);
    press(&mut a, KeyCode::Backspace);
    ch(&mut a, 'Y');
    let got = log.borrow().system.last().unwrap().clone();
    assert_eq!(got, "ノート\ttitle\tstatus\nb.md\t買い物 リスト\t");
    // 複数の行(行の選択 NV-5 が入ったら同じ口で)。
    let rows = a.rows.clone();
    assert_eq!(
        a.rows_tsv(&rows),
        "ノート\ttitle\tstatus\na.md\t会議\t進行中\nb.md\t買い物 リスト\t"
    );
}

#[test]
fn test_out_1_one_side_fails_still_copies() {
    // [utest -> req~output.copy-one-side-fails~1] OS のクリップボードが失敗しても止まらず、OSC 52 は出してメッセージ行で知らせる。
    let (_t, mut a) = make("out1b", NOTES);
    let log = memory(&mut a, true);
    ch(&mut a, 'y');
    assert_eq!(log.borrow().osc.len(), 1);
    let m = a.message.clone().unwrap();
    assert!(m.contains("OSC 52 だけ") && m.contains("試験の失敗"), "{m}");
}

#[test]
fn test_sr_18_ctrl_c_copies_while_loading() {
    // [utest -> req~screen.default-keys~2, req~output.copy-one-side-fails~1] 読み込み中に Ctrl+C → コピーになり、読み込みは止まらない。
    let tmp = Tmp::new("sr18c");
    for i in 0..50 {
        tmp.write(&format!("n{i:02}.md"), &format!("---\nn: {i}\n---\n"));
    }
    let src = mdgrid::source::markdown::Markdown::open(&[tmp.notes()]).unwrap();
    let mut a = super::App::new(Box::new(src), super::ColorMode::None);
    while a.rows.is_empty() {
        a.load_step(1);
    }
    assert!(!a.loaded());
    let log = memory(&mut a, false);
    ctrl(&mut a, 'c');
    assert_eq!(log.borrow().osc.len(), 1);
    assert!(!a.cancelled);
    while !a.loaded() {
        a.load_step(100);
    }
    assert_eq!(a.rows.len(), 50);
}

#[cfg(unix)]
#[test]
fn test_sr_8_sigint_while_editor_does_not_kill_mdgrid() {
    // [utest -> req~screen.editor-reload~1, req~screen.editor-fallback~1] エディタを待つ間に Ctrl+C(SIGINT)・SIGQUIT が mdgrid に届いても落ちない(ためた変更が消えない)。
    // 子のスクリプトが親(この試験のプロセス)に SIGINT と SIGQUIT を送る。子は既定の扱いに戻っている。
    // 開くノートのためた変更は開く前に書く(screen.editor-save-first)ので、ためた変更はほかのノート(b)に置く。
    let _lock = editor_lock();
    let (t, mut a) = make(
        "sr8s",
        &[
            ("a.md", "---\nstatus: 前\ntitle: t\n---\n"),
            ("b.md", "---\nstatus: 前\ntitle: t\n---\n"),
        ],
    );
    a.row = 1;
    col_named(&mut a, "title");
    press(&mut a, KeyCode::Backspace);
    a.row = 0;
    let sh = t.0.join("int.sh");
    std::fs::write(
        &sh,
        "#!/bin/sh\nkill -INT $PPID\nkill -QUIT $PPID\ntrap '' INT\necho ok > \"$(dirname \"$1\")/../done\"\n",
    )
    .unwrap();
    ch(&mut a, 'e');
    a.open_editor(&format!("/bin/sh {}", sh.display()), &mut |_| Ok(()));
    assert!(a.message.as_deref().unwrap().contains("エディタから戻った"));
    assert!(t.0.join("done").exists());
    assert_eq!(a.changes.count(), 1);
}

#[cfg(unix)]
#[test]
fn test_sr_8_nested_ignore_restores_only_on_last_drop() {
    // [utest -> req~screen.editor-reload~1, req~screen.editor-fallback~1, req~screen.editor-no-shell~1, req~screen.editor-path-one-arg~1] 無視は数で数える。重ねた無視の先のほうを落としても無視のまま、両方落とすと元に戻る
    // (並列の試験が互いの無視を早く戻して、エディタ待ちの間の SIGINT で落ちないため)。
    use super::external::sig::{is_ignored, Ignore, SIGINT, SIGQUIT};
    let _lock = editor_lock();
    let before = [is_ignored(SIGINT), is_ignored(SIGQUIT)];
    let first = Ignore::new();
    let second = Ignore::new();
    assert!(is_ignored(SIGINT) && is_ignored(SIGQUIT));
    drop(first);
    assert!(is_ignored(SIGINT) && is_ignored(SIGQUIT));
    drop(second);
    assert_eq!([is_ignored(SIGINT), is_ignored(SIGQUIT)], before);
    assert_eq!(before, [false, false]);
}

/// 名前だけ .md のほかのファイル(ZIP の頭の印と NUL)の中身。UTF-8 としては読める。
const ZIP_LIKE: &str = "PK\u{3}\u{4}\u{14}\u{0}\u{0}\u{0}report.txt\u{0}\u{0}";

#[test]
fn test_wb_refuse_not_text_editor() {
    // [utest -> req~write-back.refuse-not-text~1] 名前だけ .md のファイル(先頭に NUL)の行で `e` → エディタを起動せず(端末も戻さず)、メッセージ行に理由を出す。
    let _lock = editor_lock();
    let (_t, mut a) = make(
        "ntedit",
        &[("archive.md", ZIP_LIKE), ("b.md", "---\ns: 1\n---\n")],
    );
    a.row = a
        .rows
        .iter()
        .position(|r| a.src.label(r) == "archive.md")
        .unwrap();
    ch(&mut a, 'e');
    let mut calls = Vec::new();
    a.open_editor("/nonexistent/mdgrid-editor", &mut |l| {
        calls.push(l);
        Ok(())
    });
    assert_eq!(calls, Vec::<bool>::new());
    let m = a.message.clone().unwrap_or_default();
    assert!(m.contains("archive.md"), "{m}");
    assert!(m.contains("テキストでない"), "{m}");
}

#[test]
fn test_wb_refuse_utf16_editor_opens() {
    // [utest -> req~write-back.refuse-utf16~1] UTF-16 のノートは文字のファイルなので、`e` でエディタに渡す(起動できないエディタで、起動を試みたことを見る)。
    let _lock = editor_lock();
    let (t, mut a) = make("u16edit", &[("u.md", "x\n"), ("b.md", "---\ns: 1\n---\n")]);
    let mut bytes = vec![0xFF, 0xFE];
    for u in "---\ns: 1\n---\n".encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    std::fs::write(t.notes().join("u.md"), &bytes).unwrap();
    a.row = a
        .rows
        .iter()
        .position(|r| a.src.label(r) == "u.md")
        .unwrap();
    ch(&mut a, 'e');
    let mut calls = Vec::new();
    a.open_editor("/nonexistent/mdgrid-editor", &mut |l| {
        calls.push(l);
        Ok(())
    });
    assert_eq!(calls, vec![true, false]);
    let m = a.message.clone().unwrap_or_default();
    assert!(m.contains("エディタを起動できない"), "{m}");
}

/// パレットで `copy_file` を選んで実行する。
fn run_copy_file(a: &mut super::App) {
    ch(a, ':');
    typing(a, "copy_file");
    press(a, KeyCode::Enter);
}

#[test]
fn test_copy_file_whole_note() {
    // [utest -> req~output.copy-file~1] パレットの `copy_file` は、選んだ行のノートのファイルの中身をそのまま、OSC 52 と OS のクリップボードへ。
    let text = "---\ntitle: 会議\n---\n本文の1行\n";
    let (_t, mut a) = make("copyfile1", &[("a.md", text)]);
    let log = memory(&mut a, false);
    run_copy_file(&mut a);
    {
        let l = log.borrow();
        assert_eq!(l.system, vec![text.to_string()]);
        let want = format!("\x1b]52;c;{}\x07", base64(text.as_bytes()));
        assert_eq!(l.osc, vec![want.into_bytes()]);
    }
    let msg = a.message.clone().unwrap();
    assert!(msg.contains("a.md") && msg.contains("コピーした"), "{msg}");
    assert_eq!(a.mode, Mode::Table);
}

#[test]
fn test_copy_file_readonly() {
    // [utest -> req~output.copy-file~1] 読むだけの起動でも、同じくコピーされる。
    let text = "---\ntitle: 会議\n---\n本文の1行\n";
    let (_t, mut a) = make("copyfile2", &[("a.md", text)]);
    a.readonly = true;
    let log = memory(&mut a, false);
    run_copy_file(&mut a);
    assert_eq!(log.borrow().system, vec![text.to_string()]);
}

#[test]
fn test_copy_file_unreadable() {
    // [utest -> req~output.copy-file~1] 外で消されたファイルは、何も送らず、理由を出す。
    let (t, mut a) = make("copyfile3", &[("a.md", "---\ntitle: 会議\n---\n")]);
    let log = memory(&mut a, false);
    std::fs::remove_file(t.notes().join("a.md")).unwrap();
    run_copy_file(&mut a);
    let l = log.borrow();
    assert!(l.system.is_empty() && l.osc.is_empty());
    let msg = a.message.clone().unwrap();
    assert!(msg.contains("a.md") && msg.contains("読めない"), "{msg}");
}
