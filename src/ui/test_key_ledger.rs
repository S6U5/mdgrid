//! 既定のキーの変更の台帳と、前の版の既定のキーの試験(keyboard.changes-ledger・keyboard.names-stay・
//! keyboard.base-version・keyboard.base-new-actions・keyboard.config-wins)。
//!
//! 台帳の最初の版の既定のキーの写しは `key_ledger/keys-0.8.tsv`(`BINDINGS`)と `key_ledger/vim-0.8.tsv`
//! (`VIM_BINDINGS`)。v0.8.0 の表をそのまま書き出したもので、書き換えない。

use super::*;
use crate::ui::keymap::{lookup, rebind, BINDINGS, VIM_BINDINGS};
use crate::ui::test_screen::{ch, make};
use mdgrid::config::Config;
use std::collections::BTreeMap;

const SNAPSHOT: &str = include_str!("key_ledger/keys-0.8.tsv");
const VIM_SNAPSHOT: &str = include_str!("key_ledger/vim-0.8.tsv");

/// 写しの行(モード, キー, 動作の名前)。
fn rows(tsv: &str) -> Vec<(String, String, String)> {
    tsv.lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut p = l.split('\t').map(str::to_string);
            (p.next().unwrap(), p.next().unwrap(), p.next().unwrap())
        })
        .collect()
}

/// 表の (モード, キー) → 動作の名前。
fn named(table: &[Binding]) -> BTreeMap<(String, String), String> {
    table
        .iter()
        .map(|b| {
            (
                (b.mode.name().to_string(), b.key.to_string()),
                b.action.name().to_string(),
            )
        })
        .collect()
}

/// 写しに台帳の行(`vim` の側だけ)を版の順に当てたものと、今の表 `now` との違い。違いごとに、モード・キー・台帳から
/// 作った動作・今の動作の1行(台帳の行の「前」が当てる前の表と食い違うときも1行)。
fn ledger_gaps(snapshot: &str, ledger: &[Change], vim: bool, now: &[Binding]) -> Vec<String> {
    let mut built: BTreeMap<(String, String), String> = rows(snapshot)
        .into_iter()
        .map(|(m, k, a)| ((m, k), a))
        .collect();
    let mut gaps = Vec::new();
    for c in ledger.iter().filter(|c| c.vim == vim) {
        let at = (c.mode.name().to_string(), c.key.to_string());
        let was = built.get(&at).cloned();
        let before = c.before.map(|a| a.name().to_string());
        if was != before {
            gaps.push(format!(
                "台帳の {} の行 {} `{}`: 前の動作 {:?} が、その前の表の {:?} と食い違う",
                c.version, at.0, at.1, before, was
            ));
        }
        match c.after {
            Some(a) => built.insert(at, a.name().to_string()),
            None => built.remove(&at),
        };
    }
    let now = named(now);
    for key in built
        .keys()
        .chain(now.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        if built.get(key) != now.get(key) {
            gaps.push(format!(
                "{} `{}`: 写しと台帳からは {:?}、今の既定は {:?}(台帳に1行足す)",
                key.0,
                key.1,
                built.get(key),
                now.get(key)
            ));
        }
    }
    gaps
}

#[test]
fn test_ledger_rebuilds_current_defaults() {
    // [utest -> req~keyboard.changes-ledger~1] 写しに台帳を当てると、今の既定のキーになる(書き忘れがあれば、
    // モードとキーを出して落ちる)。vim モードのキーも同じ。
    let gaps = ledger_gaps(SNAPSHOT, LEDGER, false, BINDINGS);
    assert!(
        gaps.is_empty(),
        "既定のキーと台帳が合わない:\n{}",
        gaps.join("\n")
    );
    let gaps = ledger_gaps(VIM_SNAPSHOT, LEDGER, true, VIM_BINDINGS);
    assert!(
        gaps.is_empty(),
        "vim モードのキーと台帳が合わない:\n{}",
        gaps.join("\n")
    );
}

#[test]
fn test_ledger_catches_a_change_left_out() {
    // [utest -> req~keyboard.changes-ledger~1] 既定を1つ変えて台帳に行を足さなければ、変わったモードとキーを出して
    // 落ち、その行を足せば通る。今の表の表の画面の `x`(操作の一覧)を、新しいノートに変えたとする。
    let mut now: Vec<Binding> = BINDINGS.to_vec();
    let at = now
        .iter()
        .position(|b| b.mode == Mode::Table && b.key == "x")
        .unwrap();
    now[at].action = Action::NewNote;
    let gaps = ledger_gaps(SNAPSHOT, LEDGER, false, &now);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(gaps[0].starts_with("table `x`"), "{gaps:?}");
    let mut ledger = LEDGER.to_vec();
    ledger.push(Change {
        version: Version(0, 9),
        vim: false,
        mode: Mode::Table,
        key: "x",
        before: Some(Action::Menu),
        after: Some(Action::NewNote),
    });
    assert_eq!(
        ledger_gaps(SNAPSHOT, &ledger, false, &now),
        Vec::<String>::new()
    );
}

#[test]
fn test_ledger_versions_in_order() {
    // [utest -> req~keyboard.changes-ledger~1] 台帳の版は最初の版より後で、古い順に並ぶ(版より後の行を戻して前の版を
    // 作るので)。まだ出していない版の行は、次のマイナーの版までに限る。
    let now = Version::current();
    let mut last = OLDEST;
    for c in LEDGER {
        assert!(c.version > OLDEST, "{c:?}");
        assert!(c.version >= last, "版の順が逆: {c:?}");
        assert!(c.version <= Version(now.0, now.1 + 1), "{c:?}");
        last = c.version;
    }
}

/// 前の版で出した (モードの名前, 動作の名前): 写しの全部と、台帳で足した動作。
fn released_names() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = rows(SNAPSHOT)
        .into_iter()
        .chain(rows(VIM_SNAPSHOT))
        .map(|(m, _, a)| (m, a))
        .collect();
    out.extend(LEDGER.iter().filter_map(|c| {
        c.after
            .map(|a| (c.mode.name().to_string(), a.name().to_string()))
    }));
    out.sort();
    out.dedup();
    out
}

/// 名前を今の版の設定に書いて読み、当たらない (モード, 動作) と警告を返す。キーはどのモードでも空いている `alt+z`。
fn unreadable(names: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for (mode, action) in names {
        let Some(m) = Mode::by_name(mode) else {
            out.push(format!("モード {mode}"));
            continue;
        };
        let mut table: Vec<Binding> = keymap::defaults().cloned().collect();
        assert!(
            lookup(&table, m, "Alt+z").is_none(),
            "{mode} で Alt+z が空いていない"
        );
        let warnings = rebind(
            &mut table,
            &[(mode.clone(), "alt+z".to_string(), action.clone())],
        );
        match lookup(&table, m, "Alt+z") {
            Some(a) if warnings.is_empty() && Action::by_name(action) == Some(a) => {}
            got => out.push(format!("{mode} の {action}: {got:?} {warnings:?}")),
        }
    }
    out
}

#[test]
fn test_released_names_still_read() {
    // [utest -> req~keyboard.names-stay~1] 前の版で出した動作の名前とモードの名前を今の版の設定に書いて読むと、全部が
    // 同じ動作とモードに割り当たり、警告を出さない。
    let names = released_names();
    assert!(names.len() > 300, "{}", names.len());
    let bad = unreadable(&names);
    assert!(
        bad.is_empty(),
        "前の版の名前が読めない:\n{}",
        bad.join("\n")
    );
}

#[test]
fn test_renamed_action_without_old_name_fails() {
    // [utest -> req~keyboard.names-stay~1] 動作の名前を `new_note` から別の名前に直して前の名前を読む口を残さなければ、
    // 前の名前は読めずに落ちる(今の版に無い名前で確かめる)。
    let names = vec![
        ("table".to_string(), "new_note".to_string()),
        ("table".to_string(), "make_note".to_string()),
    ];
    let bad = unreadable(&names);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].starts_with("table の make_note"), "{bad:?}");
}

/// 0.10 で表の画面の `x` の既定を、操作の一覧(0.9)から並べ替えの窓に変えたとする今の表と台帳(例)。
fn x_changed() -> (Vec<Binding>, Vec<Change>) {
    let mut now: Vec<Binding> = BINDINGS.to_vec();
    let sort_menu = now
        .iter()
        .find(|b| b.mode == Mode::Table && b.action == Action::SortMenu)
        .cloned()
        .unwrap();
    let at = now
        .iter()
        .position(|b| b.mode == Mode::Table && b.key == "x")
        .unwrap();
    now[at] = Binding {
        key: "x",
        ..sort_menu
    };
    let ledger = vec![Change {
        version: Version(0, 10),
        vim: false,
        mode: Mode::Table,
        key: "x",
        before: Some(Action::Menu),
        after: Some(Action::SortMenu),
    }];
    (now, ledger)
}

#[test]
fn test_base_uses_that_versions_keys() {
    // [utest -> req~keyboard.base-version~1] 0.10 で `x` の既定を変えても、base = "0.9" なら `x` は操作の一覧を開き、
    // base を書かなければ 0.10 の既定の動作をする。
    let (now, ledger) = x_changed();
    let old = rewind(&now, &ledger, Version(0, 9), false);
    assert_eq!(lookup(&old.keys, Mode::Table, "x"), Some(Action::Menu));
    assert_eq!(lookup(&now, Mode::Table, "x"), Some(Action::SortMenu));
    // "0.9" も "0.9.3" も 0.9(tbd~keyboard.base-version-form)。
    assert_eq!(Version::parse("0.9"), Some(Version(0, 9)));
    assert_eq!(Version::parse("0.9.3"), Some(Version(0, 9)));
    assert_eq!(Version::parse("0.10"), Some(Version(0, 10)));
    assert!(Version(0, 10) > Version(0, 9));
}

#[test]
fn test_base_newer_or_not_a_string_is_ignored() {
    // [utest -> req~keyboard.base-version~1] base = "9.9"(今の版より新しい)は警告を1行出し、今の版の既定で動く。
    let (_t, mut a) = make("key_base_newer", &[("a.md", "---\nx: 1\n---\n")]);
    let w = a.configure(&Config {
        keys_base: Some("9.9".into()),
        ..Config::default()
    });
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("9.9"), "{w:?}");
    assert_eq!(named(&a.keys), named(BINDINGS));
    // base = 9(文字列でない)は、設定を読むときに警告を1行出して base を無視する。
    let (c, w) = mdgrid::config::parse("[keys]\nbase = 9\n").unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("keys.base"), "{w:?}");
    assert_eq!(c.keys_base, None);
    // 読めない版と台帳の最初の版より前の版も、警告を1行出す(前は最初の版の既定で動く)。
    assert_eq!(resolve_base("0.x").0, None);
    assert!(resolve_base("0.x").1.is_some());
    assert_eq!(resolve_base("0.5").0, Some(OLDEST));
    assert!(resolve_base("0.5").1.is_some());
    assert_eq!(resolve_base("0.8"), (Some(OLDEST), None));
}

#[test]
fn test_base_of_this_version_keeps_todays_keys() {
    // [utest -> req~keyboard.base-version~1] 今の版を base に書けば、今の版の既定のまま(警告なし)。
    let (_t, mut a) = make("key_base_now", &[("a.md", "---\nx: 1\n---\n")]);
    let now = Version::current().to_string();
    let w = a.configure(&Config {
        keys_base: Some(now),
        ..Config::default()
    });
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(named(&a.keys), named(BINDINGS));
}

/// 0.9 に無かった並べ替えの窓を、0.10 で表の画面のキー `key` だけに足したとする今の表と台帳(例)。
fn sort_menu_added(key: &'static str) -> (Vec<Binding>, Vec<Change>) {
    let sort_menu = BINDINGS
        .iter()
        .find(|b| b.mode == Mode::Table && b.action == Action::SortMenu)
        .cloned()
        .unwrap();
    let mut now: Vec<Binding> = BINDINGS
        .iter()
        .filter(|b| !(b.mode == Mode::Table && (b.action == Action::SortMenu || b.key == key)))
        .cloned()
        .collect();
    let before = lookup(BINDINGS, Mode::Table, key);
    now.push(Binding { key, ..sort_menu });
    let ledger = vec![Change {
        version: Version(0, 10),
        vim: false,
        mode: Mode::Table,
        key,
        before,
        after: Some(Action::SortMenu),
    }];
    (now, ledger)
}

#[test]
fn test_base_gets_new_action_on_a_free_key() {
    // [utest -> req~keyboard.base-new-actions~1] 0.10 で表の画面に既定のキー `X` の新しい動作を足し、0.9 の表の画面に
    // `X` が無ければ、base = "0.9" でも `X` で新しい動作をする。
    assert!(lookup(BINDINGS, Mode::Table, "X").is_none());
    let (now, ledger) = sort_menu_added("X");
    let old = rewind(&now, &ledger, Version(0, 9), false);
    assert_eq!(lookup(&old.keys, Mode::Table, "X"), Some(Action::SortMenu));
    assert!(old.keyless.is_empty(), "{:?}", old.keyless);
}

#[test]
fn test_base_keeps_old_action_on_a_clashing_key() {
    // [utest -> req~keyboard.base-new-actions~1] 0.10 で足した新しい動作の既定のキーが、0.9 の表の画面で別の動作に
    // 使われていれば(`x` は操作の一覧)、base = "0.9" ではそのキーは 0.9 の動作をし、新しい動作はキーの無い動作として
    // 残る(パレットとヘルプからは test_keyless_action_in_palette_and_help)。
    let (now, ledger) = sort_menu_added("x");
    assert_eq!(lookup(&now, Mode::Table, "x"), Some(Action::SortMenu));
    let old = rewind(&now, &ledger, Version(0, 9), false);
    assert_eq!(lookup(&old.keys, Mode::Table, "x"), Some(Action::Menu));
    assert!(!old
        .keys
        .iter()
        .any(|b| b.mode == Mode::Table && b.action == Action::SortMenu));
    assert!(old
        .keyless
        .iter()
        .any(|b| b.mode == Mode::Table && b.action == Action::SortMenu));
}

#[test]
fn test_keyless_action_in_palette_and_help() {
    // [utest -> req~keyboard.base-new-actions~1] キーの付かない新しい動作は、パレットとヘルプから使える
    // (頻度表を、キーの付かない動作に移して確かめる)。
    let (_t, mut a) = make("key_keyless", &[("a.md", "---\nx: 1\n---\n")]);
    let freq: Vec<Binding> = a
        .keys
        .iter()
        .filter(|b| b.mode == Mode::Table && b.action == Action::Freq)
        .cloned()
        .collect();
    assert!(!freq.is_empty());
    a.keys
        .retain(|b| !(b.mode == Mode::Table && b.action == Action::Freq));
    a.keyless = freq;
    let cands = crate::ui::help::candidates(&a, "freq");
    assert!(
        cands
            .iter()
            .any(|c| c.target == crate::ui::help::Target::Run(Action::Freq)),
        "パレットの候補に頻度表が無い"
    );
    // ヘルプの「今押せるキー(表)」の節に、パレットに打つ名前を添えて出る(Enter でもできる。screen.help-run)。
    let lines = crate::ui::help::help_lines(&a, Mode::Table, 80);
    let now: Vec<&String> = lines
        .iter()
        .skip(1)
        .take_while(|(_, head)| !head)
        .map(|(t, _)| t)
        .collect();
    assert!(now.iter().any(|t| t.contains(":freq")), "{now:?}");
    ch(&mut a, '?');
    assert_eq!(a.mode, Mode::Help);
}

#[test]
fn test_config_keys_win_over_base_and_today() {
    // [utest -> req~keyboard.config-wins~1] `[keys] base = "0.9"` と `[keys.table]` の `"x" = "new_note"` なら、表の画面の
    // `x` で新しいノートを作り始める(base は今ある最初の版 0.8 で確かめる)。
    let (_t, mut a) = make("key_config_wins", &[("a.md", "---\nx: 1\n---\n")]);
    let w = a.configure(&Config {
        keys_base: Some(OLDEST.to_string()),
        keys: vec![("table".into(), "x".into(), "new_note".into())],
        ..Config::default()
    });
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(lookup(&a.keys, Mode::Table, "x"), Some(Action::NewNote));
    // [utest -> req~keyboard.config-wins~1] `x` の既定を別の動作に変えた版でも、設定の `"x" = "new_note"` が効く。
    let (mut now, _) = x_changed();
    let w = rebind(&mut now, &[("table".into(), "x".into(), "new_note".into())]);
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(lookup(&now, Mode::Table, "x"), Some(Action::NewNote));
}

#[test]
fn test_changed_since_skips_own_keys_and_other_versions() {
    // [utest -> req~keyboard.changes-notice~1] 前に起動した版より後で今の版までに変わったキーだけを知らせ、設定で
    // 自分のキーを書いたものは除く。
    let last = Version(0, 8);
    let next = Version(0, 9);
    let all = changed_since(last, next, false, &[]);
    assert_eq!(
        all.len(),
        LEDGER.iter().filter(|c| c.version == next).count()
    );
    assert!(changed_since(next, next, false, &[]).is_empty());
    let own: Vec<(Mode, String)> = all.iter().map(|c| (c.mode, c.key.to_string())).collect();
    assert!(changed_since(last, next, false, &own).is_empty());
}
