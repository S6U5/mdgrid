//! workspace.switch-keep: この起動で開いた表を覚えておき、戻ったら開き直さずに使う(keep.rs)。期待値は要求の
//! 受け入れの例から取った。見本: notes/ に a(todo)と b(done)。本物の実行ファイルの切り替えは
//! tests/test_switch_e2e.rs で見る。

use super::keep::*;
use super::test_screen::{make, Tmp};
use super::App;
use mdgrid::source::RowId;
use mdgrid::writeback::NewValue;

const A: &str = "---\nstatus: todo\n---\n";
const B: &str = "---\nstatus: done\n---\n";

fn fixture(name: &str) -> (Tmp, App) {
    make(name, &[("a.md", A), ("b.md", B)])
}

fn key(tmp: &Tmp) -> KeepKey {
    KeepKey::new(&tmp.notes(), None)
}

/// 設定のフォルダ(一時フォルダの config)の印。
fn stamp_of(tmp: &Tmp) -> Stamp {
    let cfg = tmp.0.join("config");
    std::fs::create_dir_all(&cfg).unwrap();
    stamp(Some(&cfg), None, &tmp.notes())
}

fn row_of(tmp: &Tmp, name: &str) -> RowId {
    RowId(
        tmp.notes()
            .join(name)
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
    )
}

#[test]
fn test_kept_table_comes_back_with_its_selected_row() {
    // [utest -> req~workspace.switch-keep~1] tasks で b の行を選んでから離れる → 戻る → b の行が選ばれている。
    let (tmp, mut app) = fixture("keep-row");
    assert!(app.select_note(&tmp.notes().join("b.md")));
    let mut kept = Kept::default();
    kept.put(key(&tmp), stamp_of(&tmp), app, "vi".into());
    let (mut back, editor) = kept.take(&key(&tmp), &stamp_of(&tmp)).expect("覚えた表");
    back.resume_kept();
    assert_eq!(editor, "vi");
    assert_eq!(back.cur_row(), Some(row_of(&tmp, "b.md")));
    assert!(!back.quit);
    assert!(kept.is_empty());
}

#[test]
fn test_kept_table_reads_notes_changed_while_away() {
    // [utest -> req~workspace.switch-keep~1] 離れているあいだに外で a の状態を todo から doing に書き換える → 戻る →
    // a の状態は doing。
    let (tmp, app) = fixture("keep-outside");
    let mut kept = Kept::default();
    kept.put(key(&tmp), stamp_of(&tmp), app, "vi".into());
    // 更新時刻が同じ秒に収まっても、大きさで変わったと分かるように長さを変える。
    tmp.write("a.md", "---\nstatus: doing\n---\n");
    let (mut back, _) = kept.take(&key(&tmp), &stamp_of(&tmp)).expect("覚えた表");
    back.resume_kept();
    let row = row_of(&tmp, "a.md");
    assert_eq!(back.plain(&row, "status"), "doing");
}

#[test]
fn test_changed_config_opens_the_table_again() {
    // [utest -> req~workspace.switch-keep~1] 離れているあいだに config.toml を書き換える → 戻るときは覚えた表を使わない
    // (開き直す)。
    let (tmp, app) = fixture("keep-config");
    let mut kept = Kept::default();
    kept.put(key(&tmp), stamp_of(&tmp), app, "vi".into());
    std::fs::write(tmp.0.join("config").join("config.toml"), "poll_ms = 500\n").unwrap();
    assert!(kept.take(&key(&tmp), &stamp_of(&tmp)).is_none());
    assert!(kept.is_empty());
}

#[test]
fn test_table_with_pending_changes_is_not_kept() {
    // [utest -> req~workspace.switch-keep~1] ためた変更を捨てて離れた表は覚えない(戻ったら開き直す)。
    let (tmp, mut app) = fixture("keep-pending");
    let row = row_of(&tmp, "a.md");
    app.changes.set_cells(
        app.src.as_ref(),
        &[(row, "status".into(), NewValue::Str("doing".into()))],
    );
    assert_eq!(app.changes.count(), 1);
    let mut kept = Kept::default();
    kept.put(key(&tmp), stamp_of(&tmp), app, "vi".into());
    assert!(kept.is_empty());
}

#[test]
fn test_only_the_newest_tables_are_kept() {
    // [no-req: 覚える数の上限(KEEP_LIMIT)は実装の決め。超えたらいちばん前に覚えたものから捨てる]
    let mut kept = Kept::default();
    let mut tmps = Vec::new();
    for i in 0..=KEEP_LIMIT {
        let (tmp, app) = fixture(&format!("keep-limit-{i}"));
        kept.put(key(&tmp), stamp_of(&tmp), app, "vi".into());
        tmps.push(tmp);
    }
    assert_eq!(kept.len(), KEEP_LIMIT);
    assert!(kept.take(&key(&tmps[0]), &stamp_of(&tmps[0])).is_none());
    let last = &tmps[KEEP_LIMIT];
    assert!(kept.take(&key(last), &stamp_of(last)).is_some());
}
