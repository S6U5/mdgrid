#![cfg(unix)]
//! 木の画面(TR-1・TR-2・TR-3・TR-4・TR-6)の、本物の実行ファイルでの確かめ(端末 80×24)。値は作ったもの。

use crate::pty;

use pty::{wait_file, TempDir, Tui};

/// 印の [[table]] に `tree_line` を書いた根と、その下の表 `bm`。
fn root(tag: &str, tree_line: &str) -> TempDir {
    let home = TempDir::new(tag);
    let h = home.path();
    let w = |rel: &str, text: &str| {
        let p = h.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w(
        ".mdgrid/workspace.toml",
        &format!("[[table]]\nname = \"BM\"\npath = \"bm\"\n{tree_line}\n"),
    );
    w(
        "bm/alpha.md",
        "---\nfolder: bar > 開発\norder: 20\nurl: https://example.com/alpha\n---\n",
    );
    w("bm/beta.md", "---\nfolder: bar > 開発\norder: 10\n---\n");
    w(
        "bm/gamma.md",
        "---\nfolder: bar > 開発 > Web\norder: 1\n---\n",
    );
    w("bm/delta.md", "---\nfolder: other\n---\n");
    w("bm/eps.md", "---\nfolder: \"\"\n---\n");
    std::fs::create_dir_all(h.join("state")).unwrap();
    home
}

/// 行に `a` と `b` がこの順で、間に空白だけを挟んで並ぶか(木の名前と数)。
fn name_count(s: &str, name: &str, count: &str) -> bool {
    s.lines().any(|l| {
        l.find(name).is_some_and(|i| {
            let rest = l[i + name.len()..].trim_start();
            rest.starts_with(count)
                && !rest[count.len()..].starts_with(|c: char| c.is_ascii_digit())
        })
    })
}

#[test]
fn test_tr_1_tree_screen_counts_and_jump_e2e() {
    // [stest -> req~tree.screen-type~1, req~tree.screen-view-rows~1] T で木の画面。[stest -> req~tree.folders-pane~1, req~tree.folders-count~1, req~tree.folders-none~1] 左に bar(3)・開発(3)・Web(1)・other(1)・(なし)(1)。[stest -> req~tree.layout-width~1] 80 桁では並べる。
    // [stest -> req~tree.rows-direct~1, req~tree.rows-order~1] 開発 の行は order の順(beta 10・alpha 20)。行で Enter → 表の画面でその行。
    let home = root(
        "tree-e2e",
        "tree = { path = \"folder\", order = \"order\" }",
    );
    let mut tui = Tui::spawn(&["bm"], home.path(), &[]);
    tui.wait_until("表が出る", |s| {
        s.contains("alpha") && s.contains("▦ 表 ▾")
    });
    tui.send("T");
    tui.wait_until("木の画面", |s| {
        s.contains("▤ 木 ▾") && s.contains("フォルダ") && s.contains("(なし)")
    });
    let s = tui.screen();
    for (name, n) in [
        ("▾ bar", "3"),
        ("▾ 開発", "3"),
        ("Web", "1"),
        ("other", "1"),
        ("(なし)", "1"),
    ] {
        assert!(name_count(&s, name, n), "{name} {n}:\n{s}");
    }
    // 80 桁でも左右に並べる(フォルダの窓と行の窓の題が同じ行)。
    assert!(
        s.lines()
            .any(|l| l.contains("フォルダ") && l.contains("行: ")),
        "{s}"
    );
    // 先頭の bar から 開発 へ、右の欄へ移って、先頭の行(beta)の次(alpha)で Enter。
    tui.send("k");
    tui.send("k");
    tui.send("j");
    tui.wait_until("開発 を選ぶ", |s| s.contains("行: bar > 開発"));
    let s = tui.screen();
    let beta = s.lines().position(|l| l.contains("beta")).unwrap();
    // 右の欄の名前は表のノートの欄と同じ見せ方(`.md` なし。screen.note-name-everywhere)。
    let alpha = s.lines().position(|l| l.contains("alpha")).unwrap();
    assert!(beta < alpha, "order の順:\n{s}");
    tui.send("\t");
    tui.send("k");
    tui.send("j");
    tui.send("\r");
    tui.wait_until("表の画面でその行", |s| {
        s.contains("▦ 表 ▾")
            && s.lines()
                .any(|l| l.trim_start().starts_with('>') && l.contains("alpha"))
    });
    tui.send("q");
    assert_eq!(tui.wait_exit(), 0);
}

#[test]
fn test_tr_2_empty_separator_warns_e2e() {
    // [stest -> req~tree.config-invalid~2] separator = "" → 警告1行(CLI-3 の形)で、T は木を開かない。
    let home = root(
        "tree-e2e-sep",
        "tree = { path = \"folder\", separator = \"\" }",
    );
    let mut tui = Tui::spawn(&["bm"], home.path(), &[]);
    tui.wait_until("警告", |s| s.contains("table[1].tree.separator"));
    tui.send("T");
    tui.wait_until("木の設定が無い", |s| s.contains("tree = {"));
    assert!(!tui.screen().contains("▤ 木 ▾"));
    tui.send("q");
    assert_eq!(tui.wait_exit(), 0);
}

/// 木の画面で、右の欄の題(選んだフォルダの道)が `path` になるまで `key` を送る。
fn goto_folder(tui: &mut Tui, key: &str, path: &str) {
    let title = format!("行: {path}");
    for _ in 0..8 {
        if tui
            .screen()
            .lines()
            .any(|l| l.contains(&title) && !l.contains(&format!("{title} >")))
        {
            return;
        }
        tui.send_settle(key);
    }
    panic!("フォルダ {path} が選べない:\n{}", tui.screen());
}

#[test]
fn test_tree_move_row_and_save_e2e() {
    // [stest -> req~tree.move-row-pick~1] 木の画面で other の delta を m → 左で Web を選んで Enter → Web の行に delta が出る。
    // [stest -> req~tree.move-row-pending~1] Ctrl+s で表の保存の確かめ(差分)が出て、Enter で delta の folder を `bar > 開発 > Web` に書く。キーだけで終える。
    let home = root(
        "tree-e2e-move",
        "tree = { path = \"folder\", order = \"order\" }",
    );
    let mut tui = Tui::spawn(&["bm"], home.path(), &[]);
    tui.wait_until("表が出る", |s| {
        s.contains("alpha") && s.contains("▦ 表 ▾")
    });
    tui.send("T");
    tui.wait_until("木の画面", |s| s.contains("▤ 木 ▾"));
    goto_folder(&mut tui, "j", "other");
    tui.send("\t");
    tui.send("m");
    tui.wait_until("移す先を選ぶ", |s| s.contains("移す先: delta"));
    goto_folder(&mut tui, "k", "bar > 開発 > Web");
    tui.send("\r");
    tui.wait_until("Web へ移った", |s| {
        s.contains("bar > 開発 > Web へ移した") && !s.contains("移す先: delta")
    });
    let s = tui.screen();
    assert!(s.lines().any(|l| l.contains("delta")), "{s}");
    assert!(s.lines().any(|l| l.contains("gamma")), "{s}");
    tui.send("\x13"); // Ctrl+S: 保存の確認(ためた変更の差分)
    tui.wait_for("+folder: bar > 開発 > Web");
    tui.send("\r");
    wait_file(&home.path().join("bm/delta.md"), &tui, |t| {
        t.contains("folder: bar > 開発 > Web\n")
    });
    tui.wait_until("表の画面", |s| s.contains("▦ 表 ▾"));
    tui.send("q");
    assert_eq!(tui.wait_exit(), 0);
}

#[test]
fn test_tree_reorder_e2e() {
    // [stest -> req~tree.reorder-move~1, req~tree.reorder-renumber~1] 開発 の右で alpha(2行目)を K で上へ → alpha・beta の順になり、Ctrl+s・Enter で alpha の order を 10、beta を 20 に書く。
    let home = root(
        "tree-e2e-reorder",
        "tree = { path = \"folder\", order = \"order\" }",
    );
    let mut tui = Tui::spawn(&["bm"], home.path(), &[]);
    tui.wait_until("表が出る", |s| {
        s.contains("alpha") && s.contains("▦ 表 ▾")
    });
    tui.send("T");
    tui.wait_until("木の画面", |s| s.contains("▤ 木 ▾"));
    goto_folder(&mut tui, "k", "bar > 開発");
    tui.send("\t");
    tui.send_settle("j");
    tui.send("K");
    tui.wait_until("alpha が上へ", |s| {
        let a = s.lines().position(|l| l.contains("alpha"));
        let b = s.lines().position(|l| l.contains("beta"));
        matches!((a, b), (Some(a), Some(b)) if a < b) && s.contains("振り直した")
    });
    tui.send("\x13");
    tui.wait_for("+order: 10");
    tui.send("\r");
    wait_file(&home.path().join("bm/alpha.md"), &tui, |t| {
        t.contains("order: 10\n")
    });
    wait_file(&home.path().join("bm/beta.md"), &tui, |t| {
        t.contains("order: 20\n")
    });
    tui.wait_until("表の画面", |s| s.contains("▦ 表 ▾"));
    tui.send("q");
    assert_eq!(tui.wait_exit(), 0);
}
