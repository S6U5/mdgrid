//! 詳細の表示の試験(NV-6・SR-16)。
use super::keymap::{lookup, Action, Mode, BINDINGS};
use super::test_screen::*;
use super::view;
use ratatui::crossterm::event::KeyCode;

const LONG: &str = "長い説明の値を折り返して全文を見せる。表のセルでは切れるが、詳細の表示では最後の一文字まで読める。終わり。";

fn note() -> String {
    format!("---\ntitle: 会議のメモ\ndescription: {LONG}\nstatus: 進行中\n---\n")
}

#[test]
fn test_nv_6_detail_wraps_long_value() {
    // [utest -> req~navigation.detail-wrap~1, req~navigation.detail-body~1] `K` で全プロパティを縦に。長い値は折り返して全文。
    let n = note();
    let (_t, mut a) = make(
        "nv6",
        &[
            ("a.md", n.as_str()),
            ("b.md", "---\ntitle: b\nextra: x\n---\n"),
        ],
    );
    ch(&mut a, 'K');
    assert_eq!(a.mode, Mode::Detail);
    let s = screen(&a);
    // 本文の行をつなげる(空白を除く)と全文が出る。
    let joined: String = s
        .lines()
        .skip(1)
        .take(20)
        .flat_map(|l| l.split_whitespace())
        .collect();
    assert!(joined.contains(LONG), "全文が出る: {s}");
    assert!(s
        .lines()
        .any(|l| l.contains("status") && l.contains("進行中")));
    golden("nv_6", &s);
    // 表の列はキーの無いノートでも出す(空欄。CV-1)。
    assert!(s.contains("extra"));
    assert_fits(&mut a);
}

#[test]
fn test_sr_16_detail_keys_edit_and_close() {
    // [utest -> req~screen.key-modes-per-mode~1, req~screen.key-modes-table-defaults~2, req~screen.key-modes-detail-defaults~1] 詳細の表示で Enter = 選んだプロパティの編集、Esc と `K` = 閉じる。表で `K` = 詳細、Space = 行の印。
    assert_eq!(lookup(BINDINGS, Mode::Table, "K"), Some(Action::Detail));
    assert_eq!(lookup(BINDINGS, Mode::Table, "Space"), Some(Action::Mark));
    assert_eq!(lookup(BINDINGS, Mode::Table, "Esc"), Some(Action::Escape));
    assert_eq!(lookup(BINDINGS, Mode::Detail, "Enter"), Some(Action::Edit));
    assert_eq!(lookup(BINDINGS, Mode::Detail, "Esc"), Some(Action::Close));
    assert_eq!(lookup(BINDINGS, Mode::Detail, "K"), Some(Action::Close));
    assert_eq!(Mode::Detail.label(), "詳細の表示");
    let n = note();
    let (_t, mut a) = make("sr16d", &[("a.md", n.as_str())]);
    ch(&mut a, 'K');
    // 並びは表の列の順(description, status, title)。status を選んで編集する。
    let d = a.detail.as_ref().unwrap();
    let props = a.detail_props(&d.row);
    let k = props.iter().position(|p| p == "status").unwrap();
    for _ in 0..k {
        ch(&mut a, 'j');
    }
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Edit);
    assert!(view::cursor(&a).is_some(), "入力の位置にカーソル(SR-17)");
    ctrl(&mut a, 'r');
    for _ in 0..3 {
        press(&mut a, KeyCode::Backspace);
    }
    typing(&mut a, "完了");
    assert!(screen(&a).contains("完了"));
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Detail, "確定したら詳細の表示に戻る");
    assert_eq!(a.changes.count(), 1);
    assert!(screen(&a).contains("*完了"));
    assert_fits(&mut a);
    press(&mut a, KeyCode::Esc);
    assert_eq!(a.mode, Mode::Table);
    ch(&mut a, 'K');
    ch(&mut a, 'K');
    assert_eq!(a.mode, Mode::Table);
    assert!(a.detail.is_none());
}

#[test]
fn test_ce_1_click_inside_detail_input_keeps_editing() {
    // [utest -> req~cell-edit.inline-input~1, req~cell-edit.inline-click-commit~1, req~cell-edit.inline-click-invalid~1, req~navigation.detail-edit~1] 詳細の表示からの編集で、入力ボックスの中のクリックは確定しない。外のクリックは確定する。
    let n = note();
    let (_t, mut a) = make("ce1detail", &[("a.md", n.as_str())]);
    ch(&mut a, 'K');
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Edit);
    let (x, y) = view::cursor(&a).unwrap();
    a.click(x, y);
    assert_eq!(a.mode, Mode::Edit);
    a.click(0, 20);
    assert_eq!(a.mode, Mode::Detail);
}

const THREE: &[(&str, &str)] = &[
    ("a.md", "---\nstatus: todo\nmemo: A のメモ\n---\n"),
    ("b.md", "---\nstatus: todo\nmemo: B のメモ\n---\n"),
    ("c.md", "---\nstatus: done\nmemo: C のメモ\n---\n"),
];

fn detail_row(a: &super::App) -> String {
    a.src
        .label(&a.detail.as_ref().expect("詳細が開いている").row)
}

fn detail_prop(a: &super::App) -> String {
    let d = a.detail.as_ref().unwrap();
    a.detail_props(&d.row)[d.sel].clone()
}

#[test]
fn test_detail_next_and_prev_note() {
    // [utest -> req~navigation.detail-next-note~1] a の詳細で status を選び `l` → 開いたまま b、項目は status のまま、表の行も b。`h` で a に戻る。
    let (_t, mut a) = make("detailstep1", THREE);
    col_named(&mut a, "status");
    ch(&mut a, 'K');
    assert_eq!(a.mode, Mode::Detail);
    assert_eq!(
        (detail_row(&a), detail_prop(&a)),
        ("a.md".into(), "status".into())
    );
    ch(&mut a, 'l');
    assert_eq!(a.mode, Mode::Detail);
    assert_eq!(
        (detail_row(&a), detail_prop(&a)),
        ("b.md".into(), "status".into())
    );
    assert_eq!(a.src.label(&a.cur_row().unwrap()), "b.md");
    assert!(screen(&a).contains("B のメモ"));
    ch(&mut a, 'h');
    assert_eq!(detail_row(&a), "a.md");
}

#[test]
fn test_detail_next_note_stops_at_the_end() {
    // [utest -> req~navigation.detail-next-note~1] 最後のノートの詳細で `l` → 動かず、この先に無いと言う。
    let (_t, mut a) = make("detailstep2", THREE);
    a.row = 2;
    ch(&mut a, 'K');
    assert_eq!(detail_row(&a), "c.md");
    ch(&mut a, 'l');
    assert_eq!(a.mode, Mode::Detail);
    assert_eq!(detail_row(&a), "c.md");
    assert!(a.message.is_some());
}

#[test]
fn test_detail_next_note_skips_group_headings() {
    // [utest -> req~navigation.detail-next-note~1] まとまりの最後のノートで `l` → 見出しを飛ばして、次のまとまりの最初のノート。
    let (_t, mut a) = make("detailstep3", THREE);
    a.settings.group = mdgrid::settings::Group::By {
        col: "status".into(),
        dir: mdgrid::settings::Dir::Asc,
        hide_empty: false,
    };
    a.regrid = true;
    a.refresh_if_needed();
    // done(c)・todo(a・b)の順。c の行から。
    let at = (0..a.slots.len())
        .find(|&i| matches!(a.slots[i], super::grid::Slot::Row(r) if a.src.label(&a.rows[r]) == "c.md"))
        .unwrap();
    a.row = at;
    ch(&mut a, 'K');
    assert_eq!(detail_row(&a), "c.md");
    ch(&mut a, 'l');
    assert_eq!(detail_row(&a), "a.md");
    assert!(matches!(a.slots[a.row], super::grid::Slot::Row(_)));
}
