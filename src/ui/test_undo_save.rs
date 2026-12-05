//! 保存したあとの取り消し(write-back.undo-save-*・write-back.redo-save)。期待値は specs/requirements/write-back.md の
//! 「保存の取り消し」の受け入れの例から。

//!
//! f2p-run(実装の前の版で落ちるかの確かめ)が base でもこの試験を走らせられるよう、ui/mod.rs でなく base にある
//! test_screen.rs から読む(だから道は `crate::ui::` から書く)。

use crate::ui::keymap::Mode;
use crate::ui::test_screen::{app_of, ch, ctrl, edit_cell, make, press, read, screen, typing, Tmp};
use crate::ui::{App, ColorMode};
use ratatui::crossterm::event::KeyCode;

const A: &str = "---\nstatus: todo\ntitle: A\n---\n本文 A\n";
const B: &str = "---\ndue: \"2026-09-30\"\ntitle: B\n---\n本文 B\n";

fn two(name: &str) -> (Tmp, App) {
    make(name, &[("a.md", A), ("b.md", B)])
}

fn row(a: &App, name: &str) -> usize {
    a.rows
        .iter()
        .position(|r| std::path::Path::new(&r.0).file_name() == Some(std::ffi::OsStr::new(name)))
        .unwrap()
}

/// 差分の確認を Enter で通して保存する。
fn save(a: &mut App) {
    ctrl(a, 's');
    assert_eq!(a.mode, Mode::Confirm, "{:?}", a.message);
    press(a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Table, "{:?}", a.message);
}

/// a.md の status を done に、b.md の due を 2026-10-01 に直して保存する。
fn save_both(a: &mut App) {
    let (ra, rb) = (row(a, "a.md"), row(a, "b.md"));
    edit_cell(a, ra, "status", "done");
    edit_cell(a, rb, "due", "2026-10-01");
    save(a);
    assert_eq!(a.changes.count(), 0);
}

fn pending(a: &App, name: &str, col: &str) -> Option<String> {
    let r = &a.rows[row(a, name)];
    match a.changes.pending(r, col)? {
        mdgrid::source::NewValue::Str(s) | mdgrid::source::NewValue::Date(s) => Some(s.clone()),
        v => Some(format!("{v:?}")),
    }
}

/// 外でノートを書き換える(更新時刻も進めて、外の変更として見つかるようにする)。
fn edit_outside(t: &Tmp, name: &str, text: &str) {
    let p = t.notes().join(name);
    let old = std::fs::metadata(&p).unwrap().modified().unwrap();
    std::fs::write(&p, text).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&p)
        .unwrap()
        .set_modified(old + std::time::Duration::from_secs(10))
        .unwrap();
}

fn msg(a: &App) -> String {
    a.message.clone().unwrap_or_default()
}

#[test]
fn test_undo_after_save_restores_every_written_file_byte_for_byte() {
    // [utest -> req~write-back.undo-save~1] a.md の status と b.md の("で囲んだ)due を直して保存 → `u` で2つとも保存の前と1バイトも違わない。
    let (t, mut a) = two("us-bytes");
    save_both(&mut a);
    assert_ne!(read(&t, "a.md"), A);
    assert_ne!(read(&t, "b.md"), B);
    ch(&mut a, 'u');
    assert_eq!(read(&t, "a.md"), A);
    assert_eq!(read(&t, "b.md"), B);
}

#[test]
fn test_undo_after_save_on_a_csv_ledger_restores_the_file() {
    // [utest -> req~write-back.undo-save~1] CSV の台帳の1行目の status を直して保存 → `u` で台帳のファイルが保存の前と1バイトも違わない。
    let t = Tmp::new("us-csv");
    let path = t.notes().join("台帳.csv");
    let text = "name,status\r\nx,todo\r\ny,\"wait, later\"\r\n";
    std::fs::write(&path, text).unwrap();
    let src = mdgrid::source::csv::Csv::open(&path).unwrap();
    let mut a = App::new(Box::new(src), ColorMode::None);
    a.resize(80, 24);
    while !a.loaded() {
        a.load_step(100);
    }
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    assert_ne!(std::fs::read_to_string(&path).unwrap(), text);
    ch(&mut a, 'u');
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    assert_eq!(a.changes.count(), 1, "{:?}", a.message);
}

#[test]
fn test_undone_save_comes_back_as_pending_changes() {
    // [utest -> req~write-back.undo-save-pending~1] status を done にして保存 → `u` でファイルは todo、表は done のためる変更で「未保存 1」。続けて保存すると差分を見せてから書く。
    let (t, mut a) = make("us-pending", &[("a.md", A)]);
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    let saved = read(&t, "a.md");
    ch(&mut a, 'u');
    assert_eq!(read(&t, "a.md"), A);
    assert_eq!(a.changes.count(), 1);
    assert_eq!(pending(&a, "a.md", "status").as_deref(), Some("done"));
    assert!(screen(&a).contains("未保存 1"), "{}", screen(&a));
    ctrl(&mut a, 's');
    assert_eq!(a.mode, Mode::Confirm);
    let s = screen(&a);
    assert!(s.contains("+status: done"), "{s}");
    press(&mut a, KeyCode::Enter);
    // 書き直したら、保存したときと同じバイト(外の変更と合わせたとは言わない)。
    assert_eq!(read(&t, "a.md"), saved);
    assert!(!msg(&a).contains("合わせ"), "{}", msg(&a));
}

#[test]
fn test_save_is_undone_in_the_order_it_was_done() {
    // [utest -> req~write-back.undo-save-order~1] 「メモ」を作り、status を直して保存し、title を直す → `u` ごとに title・保存・status・作成の順で戻る。
    let (t, mut a) = make("us-order", &[("a.md", A)]);
    ch(&mut a, 'a');
    typing(&mut a, "メモ");
    ctrl(&mut a, 's');
    assert_eq!(a.mode, Mode::Table, "{:?}", a.message);
    let made = read(&t, "メモ.md");
    let r = row(&a, "メモ.md");
    edit_cell(&mut a, r, "status", "done");
    save(&mut a);
    let saved = read(&t, "メモ.md");
    assert!(saved.contains("status: done"), "{saved}");
    let r = row(&a, "メモ.md");
    edit_cell(&mut a, r, "title", "新しい題");
    assert_eq!(a.changes.count(), 1);
    // 1回目: title の直しだけ。
    ch(&mut a, 'u');
    assert_eq!(a.changes.count(), 0);
    assert_eq!(read(&t, "メモ.md"), saved);
    // 2回目: 保存の取り消し。
    ch(&mut a, 'u');
    assert_eq!(read(&t, "メモ.md"), made);
    assert_eq!(pending(&a, "メモ.md", "status").as_deref(), Some("done"));
    // 3回目: status のためる変更。4回目: ノートの作成(ごみ箱へ)。
    ch(&mut a, 'u');
    assert_eq!(a.changes.count(), 0);
    assert!(t.notes().join("メモ.md").exists());
    ch(&mut a, 'u');
    assert!(!t.notes().join("メモ.md").exists());
}

#[test]
fn test_redo_rewrites_the_saved_bytes() {
    // [utest -> req~write-back.redo-save~1] 保存して `u` で取り消したあと Ctrl+R → 保存したときと1バイトも違わず「未保存 0」。
    let (t, mut a) = make("us-redo", &[("a.md", A)]);
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    let saved = read(&t, "a.md");
    ch(&mut a, 'u');
    assert_eq!(read(&t, "a.md"), A);
    ctrl(&mut a, 'r');
    assert_eq!(read(&t, "a.md"), saved);
    assert_eq!(a.changes.count(), 0);
    assert!(screen(&a).contains("未保存 0"), "{}", screen(&a));
    // もう一度取り消せる。
    ch(&mut a, 'u');
    assert_eq!(read(&t, "a.md"), A);
}

#[test]
fn test_redo_of_a_save_is_dropped_after_a_new_edit() {
    // [utest -> req~write-back.redo-save~1] 保存を取り消したあと、ためる変更を別の値に直してから Ctrl+R → やり直すものが無く、ファイルは変わらない。
    let (t, mut a) = make("us-redo-new", &[("a.md", A)]);
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    ch(&mut a, 'u');
    edit_cell(&mut a, 0, "status", "wait");
    ctrl(&mut a, 'r');
    assert_eq!(read(&t, "a.md"), A);
    assert_eq!(pending(&a, "a.md", "status").as_deref(), Some("wait"));
    assert_eq!(msg(&a), "やり直す変更が無い");
}

#[test]
fn test_undo_refuses_when_a_written_file_changed_outside() {
    // [utest -> req~write-back.undo-save-external~1] a.md と b.md を保存したあと外で b.md を直す → `u` でどちらも書かず、b.md の名前を知らせる。もう一度 `u` は前の手(無ければ「取り消すものが無い」)。
    let (t, mut a) = two("us-ext");
    save_both(&mut a);
    let saved_a = read(&t, "a.md");
    let outside = read(&t, "b.md").replace("title: B", "title: 外");
    edit_outside(&t, "b.md", &outside);
    ch(&mut a, 'u');
    assert_eq!(read(&t, "a.md"), saved_a);
    assert_eq!(read(&t, "b.md"), outside);
    let m = msg(&a);
    // 断言の文を付けない(実装の前の版で、断言の失敗として数えられるように)。
    assert!(m.contains("外で変わった") && m.contains("b.md") && !m.contains("a.md"));
    assert_eq!(a.changes.count(), 0);
    ch(&mut a, 'u');
    assert_eq!(read(&t, "a.md"), saved_a);
    assert_eq!(read(&t, "b.md"), outside);
    assert_eq!(msg(&a), "取り消す変更が無い");
}

#[test]
fn test_redo_refuses_when_the_restored_file_changed_outside() {
    // [utest -> req~write-back.undo-save-external~1] 保存を取り消したあと外で a.md を直す → Ctrl+R で a.md を書かず、a.md が外で変わったと知らせる。
    let (t, mut a) = make("us-ext-redo", &[("a.md", A)]);
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    ch(&mut a, 'u');
    let outside = A.replace("title: A", "title: 外");
    edit_outside(&t, "a.md", &outside);
    ctrl(&mut a, 'r');
    assert_eq!(read(&t, "a.md"), outside);
    let m = msg(&a);
    assert!(m.contains("外で変わった") && m.contains("a.md"));
}

#[cfg(unix)]
#[test]
fn test_undo_writes_through_a_symlink_and_keeps_the_mode() {
    // [utest -> req~write-back.undo-save-safe-write~1] シンボリックリンク link.md(先は real.md、権限 640)を直して保存 → `u` でリンクはリンクのまま、先が保存の前のバイトで、権限は 640。
    use std::os::unix::fs::PermissionsExt;
    let t = Tmp::new("us-link");
    let real = t.0.join("real.md");
    std::fs::write(&real, A).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
    let link = t.notes().join("link.md");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let mut a = app_of(&t, ColorMode::None);
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    assert_ne!(std::fs::read_to_string(&real).unwrap(), A);
    ch(&mut a, 'u');
    assert!(std::fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(std::fs::read_to_string(&real).unwrap(), A);
    let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640);
    // 一時ファイルを残さない。
    let left: Vec<_> = std::fs::read_dir(&t.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != "real.md" && n != "notes")
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[cfg(unix)]
#[test]
fn test_undo_refuses_to_write_a_note_without_write_permission() {
    if mdgrid::testkit::skip_without_permissions(
        "test_undo_refuses_to_write_a_note_without_write_permission",
    ) {
        return;
    }
    // [utest -> req~write-back.undo-save-safe-write~1] 保存したあと書き込みの権限を外す(chmod 444)→ `u` で書かずに理由を知らせ、ファイルはそのまま。
    use std::os::unix::fs::PermissionsExt;
    let (t, mut a) = make("us-perm", &[("a.md", A)]);
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    let saved = read(&t, "a.md");
    let p = t.notes().join("a.md");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o444)).unwrap();
    ch(&mut a, 'u');
    let m = msg(&a);
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(read(&t, "a.md"), saved);
    assert!(
        m.contains("保存を取り消せなかった") && m.contains("a.md"),
        "{m}"
    );
    assert_eq!(a.changes.count(), 0);
}

#[test]
fn test_undo_and_redo_of_a_save_say_which_files() {
    // [utest -> req~write-back.undo-save-message~1] a.md と b.md を保存して `u` → 保存を取り消して2ファイルを戻したことと名前。Ctrl+R → 書き直したことと名前。
    let (_t, mut a) = two("us-msg");
    save_both(&mut a);
    ch(&mut a, 'u');
    let m = msg(&a);
    assert!(m.contains("保存を取り消した") && m.contains("2件"), "{m}");
    assert!(m.contains("a.md") && m.contains("b.md"), "{m}");
    ctrl(&mut a, 'r');
    let m = msg(&a);
    assert!(
        m.contains("保存をやり直した") && m.contains("a.md") && m.contains("b.md"),
        "{m}"
    );
}

#[test]
fn test_undo_is_not_offered_for_a_save_before_reopening() {
    // [utest -> req~write-back.undo-save-session~1] 保存して閉じ、同じ表を開き直す → `u` は「取り消すものが無い」で、ファイルは変わらない。
    let (t, mut a) = make("us-session", &[("a.md", A)]);
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    let saved = read(&t, "a.md");
    drop(a);
    let mut a = app_of(&t, ColorMode::None);
    ch(&mut a, 'u');
    assert_eq!(msg(&a), "取り消す変更が無い");
    assert_eq!(read(&t, "a.md"), saved);
}

#[test]
fn test_undo_leaves_no_temporary_file_next_to_the_note() {
    // [utest -> req~write-back.undo-save-safe-write~1] 保存して `u` と Ctrl+R → フォルダには a.md だけが残り(一時ファイルを残さない)、中身は戻したバイトと書き直したバイト。
    let (t, mut a) = make("us-temp", &[("a.md", A)]);
    edit_cell(&mut a, 0, "status", "done");
    save(&mut a);
    let saved = read(&t, "a.md");
    let names = || {
        let mut v: Vec<String> = std::fs::read_dir(t.notes())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    ch(&mut a, 'u');
    assert_eq!(read(&t, "a.md"), A);
    assert_eq!(names(), ["a.md"]);
    ctrl(&mut a, 'r');
    assert_eq!(read(&t, "a.md"), saved);
    assert_eq!(names(), ["a.md"]);
}
