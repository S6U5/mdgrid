//! ノートの名前の変更とリンクの書き換え(CE-34)。

use super::keymap::{Action, Mode};
use super::test_screen::{make, press, Tmp};
use super::*;
use ratatui::crossterm::event::KeyCode;

fn select(a: &mut App, label: &str) {
    a.row = (0..a.slots.len())
        .find(|&i| matches!(a.slots[i], super::grid::Slot::Row(r) if a.src.label(&a.rows[r]).contains(label)))
        .unwrap();
}

fn rename(a: &mut App, to: &str) {
    a.apply(Action::RenameNote);
    assert_eq!(a.mode, Mode::Palette, "{:?}", a.message);
    a.palette.as_mut().unwrap().query = to.into();
    press(a, KeyCode::Enter);
}

fn notes(name: &str) -> (Tmp, App) {
    make(
        name,
        &[
            ("会議.md", "---\nstatus: todo\n---\n"),
            ("メモ.md", "---\nproject: \"[[会議]]\"\n---\n"),
            ("日記.md", "---\nrelated:\n  - \"[[会議|打ち合わせ]]\"\n  - \"[[ほか]]\"\nsee: \"[[会議#議題]]\"\n---\n"),
            ("ほか.md", "---\nproject: \"[[会議室]]\"\n---\n"),
        ],
    )
}

#[test]
fn test_ce_34_rename_and_stage_link_rewrites() {
    // [utest -> req~cell-edit.rename-note-menu~1, req~cell-edit.rename-note-links~1] 会議 → 会議(10月)。ファイルの名前が変わり、行は新しい名前で選ばれたまま。
    // メモの project、日記の related の要素と see を書き換える変更が3件ためられる。会議室は書き換えない。
    let (t, mut a) = notes("ce34a");
    select(&mut a, "会議");
    rename(&mut a, "会議(10月)");
    assert!(t.notes().join("会議(10月).md").exists());
    assert!(!t.notes().join("会議.md").exists());
    assert!(
        a.message.as_deref().unwrap_or("").contains('3'),
        "{:?}",
        a.message
    );
    let cur = a.cur_row().unwrap();
    assert!(a.src.label(&cur).contains("会議(10月)"));
    let text = |a: &App, label: &str, col: &str| {
        let r = a
            .rows
            .iter()
            .find(|r| a.src.label(r).contains(label))
            .unwrap()
            .clone();
        a.prop(&r, col)
    };
    use mdgrid::source::Value;
    assert_eq!(
        text(&a, "メモ", "project"),
        Some(Value::Str("[[会議(10月)]]".into()))
    );
    assert_eq!(
        text(&a, "日記", "see"),
        Some(Value::Str("[[会議(10月)#議題]]".into()))
    );
    assert_eq!(
        text(&a, "日記", "related"),
        Some(Value::List(vec![
            Value::Str("[[会議(10月)|打ち合わせ]]".into()),
            Value::Str("[[ほか]]".into())
        ]))
    );
    assert_eq!(
        text(&a, "ほか", "project"),
        Some(Value::Str("[[会議室]]".into()))
    );
    // ためた変更なので、ファイルはまだ書き換わっていない。
    let memo = std::fs::read_to_string(t.notes().join("メモ.md")).unwrap();
    assert!(memo.contains("[[会議]]"), "{memo}");
}

#[test]
fn test_ce_34_refuses_bad_names_and_pending_rows() {
    // [utest -> req~cell-edit.rename-note-refuse-existing~2, req~cell-edit.rename-note-refuse-pending~2] / を含む名前・もうある名前は断り、ファイルはそのまま。ためた変更のある行は始めない。
    let (t, mut a) = notes("ce34b");
    select(&mut a, "会議");
    rename(&mut a, "a/b");
    assert!(t.notes().join("会議.md").exists());
    assert!(
        a.message.as_deref().unwrap_or("").contains('/'),
        "{:?}",
        a.message
    );
    press(&mut a, KeyCode::Esc);
    rename(&mut a, "メモ");
    assert!(t.notes().join("会議.md").exists());
    assert!(
        a.message.as_deref().unwrap_or("").contains("もうある"),
        "{:?}",
        a.message
    );
    press(&mut a, KeyCode::Esc);
    // status を消す変更をためてから。
    a.col = a.cols.iter().position(|c| c == "status").unwrap();
    press(&mut a, KeyCode::Backspace);
    a.apply(Action::RenameNote);
    assert_ne!(a.mode, Mode::Palette);
    assert!(
        a.message.as_deref().unwrap_or("").contains("ためた変更"),
        "{:?}",
        a.message
    );
}

#[test]
fn test_ce_34_refuses_unsafe_note() {
    if mdgrid::testkit::skip_without_permissions("test_ce_34_refuses_unsafe_note") {
        return;
    }
    // [utest -> req~cell-edit.rename-note-refuse-unsafe~2] 読むだけのノート(書き込めない権限。write-back.refuse-unsafe-notes)の行でノートの名前を変える → 断り、理由が出て、ファイルの名前もバイトもそのまま。
    let (t, a0) = make("ce34u", &[("固定.md", "---\na: 1\n---\n")]);
    drop(a0);
    let p = t.notes().join("固定.md");
    let orig = std::fs::metadata(&p).unwrap().permissions();
    let mut perm = orig.clone();
    perm.set_readonly(true);
    std::fs::set_permissions(&p, perm).unwrap();
    let mut a = super::test_screen::app_of(&t, ColorMode::None);
    select(&mut a, "固定");
    rename(&mut a, "改名");
    let m = a.message.clone().unwrap_or_default();
    assert!(m.contains("書き込めない") || m.contains("読むだけ"), "{m}");
    assert!(!m.contains("に変えた"), "{m}");
    assert!(p.exists() && !t.notes().join("改名.md").exists());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "---\na: 1\n---\n");
    // 読み取り専用の属性のファイルは Windows で消せないので、片付けの前に元の権限へ戻す。
    std::fs::set_permissions(&p, orig).unwrap();
}

#[test]
fn test_ce_34_refuses_duplicate_key_note() {
    // [utest -> req~cell-edit.rename-note-refuse-unsafe~2] 受け入れの例のとおり、`a: 1\na: 2` を持つノート(読むだけ)の行でノートの名前を変える → 断り、ファイルの名前もバイトもそのまま。
    let (t, mut a) = make("ce34d", &[("重複.md", "---\na: 1\na: 2\n---\n")]);
    select(&mut a, "重複");
    rename(&mut a, "改名");
    let m = a.message.clone().unwrap_or_default();
    assert!(!m.contains("に変えた"), "{m}");
    let p = t.notes().join("重複.md");
    assert!(p.exists() && !t.notes().join("改名.md").exists());
    assert_eq!(
        std::fs::read_to_string(&p).unwrap(),
        "---\na: 1\na: 2\n---\n"
    );
}

#[test]
fn test_ce_34_menu_offers_rename_note() {
    // [utest -> req~cell-edit.rename-note-menu~1, req~cell-edit.rename-note-links~1] 操作の一覧の行の節に「ノートの名前を変える」が出る。
    let (_t, mut a) = notes("ce34c");
    select(&mut a, "会議");
    let items = super::menu::items(&a);
    assert!(
        items.iter().any(|i| i.action == Action::RenameNote),
        "操作の一覧に名前の変更が無い"
    );
}

#[test]
fn test_rename_links_in_registered_tables() {
    // [utest -> req~relations.rename-links~2, req~cell-edit.rename-note-links~1] 登録した別の表(議事録)のノートの
    // `project: "[[会議]]"` も、名前を変えたら書き換えがためられ、保存の前の差分にその表の名前の見出しで出て、
    // 確定で書かれる。別の表の `[[会議室]]` は書き換えない。
    let (t, mut a) = notes("relrename");
    let other = t.0.join("議事録");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(
        other.join("1回目.md"),
        "---\nproject: \"[[会議]]\"\n---\n本文\n",
    )
    .unwrap();
    std::fs::write(
        other.join("2回目.md"),
        "---\nproject: \"[[会議室]]\"\n---\n",
    )
    .unwrap();
    let place = |name: &str, path: std::path::PathBuf| mdgrid::places::Place {
        name: name.into(),
        group: String::new(),
        path,
        view: None,
    };
    a.registered = vec![place("notes", t.notes()), place("議事録", other.clone())];
    select(&mut a, "会議");
    rename(&mut a, "会議(10月)");
    // 開いている表の3件と、議事録の1件。
    assert!(
        a.message.as_deref().unwrap_or("").contains('4'),
        "{:?}",
        a.message
    );
    // ためた変更なので、まだ書かない。
    let first = std::fs::read_to_string(other.join("1回目.md")).unwrap();
    assert!(first.contains("[[会議]]"), "{first}");
    a.apply(Action::Save);
    assert_eq!(a.mode, Mode::Confirm);
    let tables: Vec<Option<String>> = a
        .review
        .as_ref()
        .unwrap()
        .items
        .iter()
        .map(|i| i.table.clone())
        .collect();
    assert!(tables.contains(&Some("議事録".into())), "{tables:?}");
    a.apply(Action::SaveAll);
    let first = std::fs::read_to_string(other.join("1回目.md")).unwrap();
    assert_eq!(first, "---\nproject: \"[[会議(10月)]]\"\n---\n本文\n");
    let second = std::fs::read_to_string(other.join("2回目.md")).unwrap();
    assert_eq!(second, "---\nproject: \"[[会議室]]\"\n---\n");
    assert_eq!(a.changes.count(), 0);
    assert!(a.link_srcs.is_empty());
}

#[test]
fn test_rename_links_in_registered_tables_kept_when_declined() {
    // [utest -> req~relations.rename-links~2] `edit.rename_links = "never"` なら、登録した別の表のノートの書き換えも
    // ためず、ファイルはそのまま。
    let (t, mut a) = notes("relrename-never");
    let other = t.0.join("議事録");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("1回目.md"), "---\nproject: \"[[会議]]\"\n---\n").unwrap();
    a.registered = vec![mdgrid::places::Place {
        name: "議事録".into(),
        group: String::new(),
        path: other.clone(),
        view: None,
    }];
    a.prof.resolved.rename_links = mdgrid::relations::RenameLinks::Never;
    select(&mut a, "会議");
    rename(&mut a, "会議(10月)");
    assert_eq!(a.changes.count(), 0);
    assert!(a.link_srcs.is_empty());
    let first = std::fs::read_to_string(other.join("1回目.md")).unwrap();
    assert_eq!(first, "---\nproject: \"[[会議]]\"\n---\n");
}
