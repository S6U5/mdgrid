//! キーだけで全部のモードに届き、どこからでも戻れ、キーを覚えていなくても画面の案内で操作できることの試験
//! (keyboard.reach-every-mode・keyboard.leave-every-mode・keyboard.essential-keys-shown・keyboard.help-key-shown)。
//!
//! 全部の画面の型(木・ガント・カンバン・グラフ・関係マップ)・リスト の列・通知の欄・vim モードの設定を持つ台帳を開き、
//! モードごとに決めたキーの並び(`path`)だけを表の画面から送って、そのモードに着くことを確かめる。モードを足して
//! ここにキーの並びを足さなければ、そのモードの名前を出して落ちる。

use super::app::{App, ColorMode};
use super::keymap::{self, display, essential, exits, Action, Mode};
use super::startup::Startup;
use super::test_screen::{buffer, text, Tmp};
use mdgrid::source::markdown::Markdown;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// 行の名前の列の次は title(Enter で1行の入力)、最後の列は tags(リストの列。`$` `Enter` で選ぶ窓)。
const NOTES: &[(&str, &str)] = &[
    (
        "a.md",
        "---\ntitle: a\nstatus: todo\nstart: 2026-10-01\ndue: 2026-10-07\nfolder: bar > dev\ntags: [x, y]\n---\n本文 [[b]]\n",
    ),
    (
        "b.md",
        "---\ntitle: b\nstatus: done\nstart: 2026-10-03\ndue: 2026-10-05\nfolder: bar\ntags: [x]\n---\n",
    ),
];

/// ワークスペースの印: 全部の画面の型の設定と、状態の列の決まり。
const MARKER: &str = "[rules.status]\nvalues = [\"todo\", \"doing\", \"done\"]\n\n[[table]]\nname = \"T\"\npath = \"notes\"\nkanban = { column = \"status\" }\ngantt = { start = \"start\", end = \"due\" }\ntree = { path = \"folder\" }\nchart = { kind = \"bar\", x = \"status\" }\n";

/// 全体の設定: 通知の欄の条件と、vim モード。
const CONFIG: &str =
    "[conditions.open]\nexpr = 'status != \"done\"'\n\n[[notices]]\ncond = \"open\"\n\n[keys]\nvim = true\n";

/// 台帳を作る(印・設定の置き場)。
fn fixture(tag: &str) -> Tmp {
    let tmp = Tmp::new(tag);
    for (n, t) in NOTES {
        tmp.write(n, t);
    }
    let marker = tmp.0.join(mdgrid::workspace::MARKER_DIR);
    std::fs::create_dir_all(&marker).unwrap();
    std::fs::write(marker.join(mdgrid::workspace::MARKER_FILE), MARKER).unwrap();
    std::fs::create_dir_all(tmp.0.join("config")).unwrap();
    tmp
}

/// 台帳を `w`×`h` の端末で開く(設定 `extra` を CONFIG に足して)。
fn boot(tmp: &Tmp, w: u16, h: u16, extra: &str) -> (App, mdgrid::condition::Scoped) {
    boot_with(tmp, w, h, &format!("{CONFIG}{extra}"))
}

/// 台帳を `w`×`h` の端末で、設定 `toml` で開く。
fn boot_with(tmp: &Tmp, w: u16, h: u16, toml: &str) -> (App, mdgrid::condition::Scoped) {
    let (config, warnings) = mdgrid::config::parse(toml).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let guard = mdgrid::condition::scoped(config.conditions.clone());
    let dir = tmp.notes();
    let src = Markdown::open(std::slice::from_ref(&dir)).unwrap();
    let mut a = App::new(Box::new(src), ColorMode::None);
    a.resize(w, h);
    a.start(Startup {
        config,
        warnings: Vec::new(),
        readonly: false,
        no_color: true,
        state_dir: Some(tmp.0.join("state")),
        config_dir: Some(tmp.0.join("config")),
        target: dir,
        base: None,
    });
    while !a.loaded() {
        a.load_step(100);
    }
    // 通知の欄は描く前に数え直す(画面と同じく、読み終えたら数える)。
    a.notice_refresh();
    a.notice_poll();
    assert_eq!(a.mode, Mode::Table);
    (a, guard)
}

/// キーの名前(`key_name` の形。`Esc`・`Enter`・`Ctrl+s`・1文字)を送る。`:name` はパレットに名前を打つ。
fn send(a: &mut App, key: &str) {
    let ev = |code, m| KeyEvent::new(code, m);
    let none = KeyModifiers::NONE;
    match key {
        "Enter" => a.key(ev(KeyCode::Enter, none)),
        "Esc" => a.key(ev(KeyCode::Esc, none)),
        "Tab" => a.key(ev(KeyCode::Tab, none)),
        "Backspace" => a.key(ev(KeyCode::Backspace, none)),
        "Down" => a.key(ev(KeyCode::Down, none)),
        k if k.starts_with("Ctrl+") => {
            let c = k.chars().last().unwrap();
            a.key(ev(KeyCode::Char(c), KeyModifiers::CONTROL));
        }
        k if k.starts_with(':') && k.len() > 1 => {
            send(a, ":");
            for c in k[1..].chars() {
                a.key(ev(KeyCode::Char(c), none));
            }
            send(a, "Enter");
        }
        k => {
            let mut cs = k.chars();
            let c = cs.next().unwrap();
            assert!(cs.next().is_none(), "知らないキー {k}");
            a.key(ev(KeyCode::Char(c), none));
        }
    }
}

/// 表の画面から、そのモードへ行くキーの並び。モードを足したら、ここに1行足す(keyboard.reach-every-mode)。
/// 足さなければ、この試験はコンパイルで落ち、足りないモード(`Mode::<名前>`)を名指しする。
fn path(m: Mode) -> &'static [&'static str] {
    match m {
        Mode::Table => &[],
        Mode::Edit => &["Enter"],
        Mode::Palette => &[":"],
        Mode::Confirm => &["Backspace", "Ctrl+s"],
        Mode::Detail => &["K"],
        Mode::Quit => &["Backspace", "q"],
        Mode::Help => &["?"],
        Mode::Search => &["/"],
        Mode::Filter => &["\\"],
        Mode::Settings => &["o"],
        Mode::SettingsText => &["o", "Enter", "Enter", "j", "Enter"],
        Mode::Chips => &["s", "f"],
        Mode::ListPick => &["$", "Enter"],
        Mode::Menu => &["x"],
        Mode::Freq => &["%"],
        Mode::Sorts => &["S"],
        Mode::Relations => &["R"],
        Mode::Drawer => &["w"],
        Mode::FilterWin => &["|"],
        Mode::FilterText => &["|", "Enter", "Enter", "j", "Enter"],
        Mode::ScreenMenu => &["V"],
        Mode::ColumnType => &[":column_type"],
        Mode::Tree => &["T"],
        Mode::Gantt => &["C"],
        Mode::Kanban => &["B"],
        Mode::Chart => &["P"],
        Mode::Notice => &["m"],
        Mode::InputNormal => &["Enter", "Esc"],
        Mode::Switch => &["W"],
        Mode::KeyChanges => &[":key_changes"],
    }
}

/// 今キーが効いているモード(vim モードの入力の欄のノーマルのモードは `input_normal`)。
fn now(a: &App) -> Mode {
    a.key_mode()
}

/// 表の画面から、`m` へキーの並びだけで行く。着いたモードを返す。
fn reach(a: &mut App, m: Mode) -> Mode {
    for k in path(m) {
        send(a, k);
    }
    now(a)
}

#[test]
fn test_every_mode_is_reached_by_keys() {
    // [utest -> req~keyboard.reach-every-mode~1] 全部の画面の型・リレーション・通知・vim モードの台帳で、表の画面から
    // モードごとに決めたキーの並びだけを送ると、全部のモードに着く(並びの無いモードは名前を出して落ちる)。
    let tmp = fixture("kb_reach");
    let mut missed = Vec::new();
    for m in Mode::ALL {
        let (mut a, _g) = boot(&tmp, 120, 30, "");
        let got = reach(&mut a, m);
        if got != m {
            missed.push(format!(
                "{}: 着いたのは {}(メッセージ: {:?})",
                m.name(),
                got.name(),
                a.message
            ));
        }
    }
    assert!(
        missed.is_empty(),
        "キーだけで着けないモード:\n{}",
        missed.join("\n")
    );
}

/// そのモードの抜ける動作のキーを押していき、表の画面に戻るか(押した数の上限つき)。
fn leave(a: &mut App) -> Result<(), String> {
    let mut pressed = Vec::new();
    for _ in 0..6 {
        if a.mode == Mode::Table && now(a) == Mode::Table {
            return Ok(());
        }
        // vim モードの入力の欄のノーマルのモードは、入力の欄のモードの抜けるキーで抜ける。
        let m = a.mode;
        let key = a
            .keys
            .iter()
            .find(|b| b.mode == m && exits(m).contains(&b.action))
            .map(|b| b.key)
            .ok_or_else(|| format!("{} に抜けるキーが無い", m.name()))?;
        send(a, key);
        pressed.push(key);
    }
    Err(format!("{pressed:?} を押しても {} のまま", a.mode.name()))
}

#[test]
fn test_every_mode_leads_back_to_the_table() {
    // [utest -> req~keyboard.leave-every-mode~1] 着いた各モードで、そのモードの抜けるキーを押していくと表の画面に戻る。
    let tmp = fixture("kb_leave");
    let mut stuck = Vec::new();
    for m in Mode::ALL.into_iter().filter(|m| *m != Mode::Table) {
        let (mut a, _g) = boot(&tmp, 120, 30, "");
        assert_eq!(reach(&mut a, m), m, "{}", m.name());
        if let Err(e) = leave(&mut a) {
            stuck.push(format!("{}: {e}", m.name()));
        }
    }
    assert!(
        stuck.is_empty(),
        "表に戻れないモード:\n{}",
        stuck.join("\n")
    );
}

#[test]
fn test_exit_keys_kept_when_config_removes_them() {
    // [utest -> req~keyboard.leave-every-mode~1] 設定でカンバンの抜けるキー(Esc・q)を全部 "none" にしても、既定の抜ける
    // キーが残り、警告を1行出す。カンバンを開いて Esc で表に戻れる。
    let tmp = fixture("kb_exit_kept");
    let (mut a, _g) = boot(&tmp, 120, 30, "");
    let (config, _) = mdgrid::config::parse(&format!(
        "{CONFIG}[keys.kanban]\n\"esc\" = \"none\"\n\"q\" = \"none\"\n"
    ))
    .unwrap();
    let w = a.configure(&config);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("close"), "{w:?}");
    send(&mut a, "B");
    assert_eq!(a.mode, Mode::Kanban);
    send(&mut a, "Esc");
    assert_eq!(a.mode, Mode::Table);
}

/// 画面の下の帯と、開いている窓の下の縁の行(案内の出る所)。
fn hint_lines(screen: &str) -> Vec<String> {
    screen
        .lines()
        .filter(|l| {
            l.starts_with(" 未保存")
                || l.contains('╰')
                || l.contains('└')
                || l.trim_start().starts_with("+-")
        })
        .map(str::to_string)
        .collect()
}

/// 案内の行に、キー `key` の案内(`キー 表示名`。`H/L`・`0〜9` はまとめたキー)が出ているか。
fn shows(lines: &[String], key: &str) -> bool {
    let shown = display(key);
    lines.iter().any(|l| {
        l.split("  ").any(|chunk| {
            let chunk = chunk.trim_matches(|c: char| " ╰└─+-│|".contains(c));
            let mut words = chunk.splitn(2, ' ');
            let keys = words.next().unwrap_or("");
            let label = words.next().unwrap_or("").trim();
            !label.is_empty() && keys.split(['/', '〜']).any(|k| k == shown)
        })
    })
}

/// モードで見せるべきキー: 大事な操作(文字を打つモードと vim のノーマルのモードは、入力の欄の決める・やめるキーも)。
fn must_show(a: &App, m: Mode) -> Vec<(Mode, Action)> {
    let mut out: Vec<(Mode, Action)> = essential(m).iter().map(|x| (m, *x)).collect();
    if m == Mode::InputNormal {
        out.extend(essential(Mode::Edit).iter().map(|x| (Mode::Edit, *x)));
    }
    out.retain(|(mm, x)| keymap::key_for(&a.keys, *mm, *x).is_some());
    out
}

#[test]
fn test_essential_keys_on_screen_at_80x24() {
    // [utest -> req~keyboard.essential-keys-shown~1] 80 桁・24 行で、各モードを開くと、そのモードの大事な操作の全部の
    // キーが下の帯か開いている窓の下の縁に、表示名と一緒に出ている(出ていなければモードと動作の名前を出して落ちる)。
    let tmp = fixture("kb_essential");
    let mut hidden = Vec::new();
    for m in Mode::ALL {
        let (mut a, _g) = boot(&tmp, 80, 24, "");
        assert_eq!(reach(&mut a, m), m, "{}", m.name());
        let screen = text(&buffer(&a));
        let lines = hint_lines(&screen);
        for (mm, x) in must_show(&a, m) {
            let key = a
                .keys
                .iter()
                .find(|b| b.mode == mm && b.action == x)
                .map(|b| b.key)
                .unwrap();
            if !shows(&lines, key) {
                hidden.push(format!(
                    "{} の {}(`{}`):\n{}",
                    m.name(),
                    x.name(),
                    display(key),
                    lines.join("\n")
                ));
            }
        }
    }
    assert!(
        hidden.is_empty(),
        "80×24 で見えない大事な操作:\n{}",
        hidden.join("\n")
    );
}

#[test]
fn test_kanban_band_shows_move_exit_and_help() {
    // [utest -> req~keyboard.essential-keys-shown~1] 80 桁・24 行のカンバンで札を選んでいると、下の帯に札を動かすキー
    // (`H` `L`)と、抜けるキーと、ヘルプのキーが表示名と一緒に出ている。
    let tmp = fixture("kb_kanban_band");
    let (mut a, _g) = boot(&tmp, 80, 24, "");
    send(&mut a, "B");
    assert_eq!(a.mode, Mode::Kanban);
    let screen = text(&buffer(&a));
    let band = screen.lines().find(|l| l.starts_with(" 未保存")).unwrap();
    for t in ["H/L 札を動かす", "Esc 表に戻る", "? ヘルプ"] {
        assert!(band.contains(t), "{t}: {band}");
    }
}

#[test]
fn test_kanban_band_follows_remapped_key() {
    // [utest -> req~keyboard.essential-keys-shown~1] 設定でカンバンの `L` を "none" にし、`n` に札を右へ動かす動作を
    // 割り当てると、80 桁・24 行のカンバンの下の帯に `n` が出て、`L` は出ない。
    let tmp = fixture("kb_kanban_remap");
    let (mut a, _g) = boot(
        &tmp,
        80,
        24,
        "\n[keys.kanban]\n\"L\" = \"none\"\n\"n\" = \"move_card_right\"\n",
    );
    send(&mut a, "B");
    let screen = text(&buffer(&a));
    let band = screen.lines().find(|l| l.starts_with(" 未保存")).unwrap();
    assert!(band.contains("H/n 札を動かす"), "{band}");
    assert!(!band.contains("L "), "{band}");
}

#[test]
fn test_help_key_on_screen_in_every_mode() {
    // [utest -> req~keyboard.help-key-shown~1] 80 桁・24 行で、文字を打つモードのほかの各モードを開くと、下の帯か開いて
    // いる窓の下の縁に、ヘルプを開くキーと表示名が出ている。ヘルプの画面ではヘルプがもう開いているので、閉じるキー。
    // 文字を打つモード(と vim モードの入力の欄のノーマルのモード)では、決めるキーとやめるキーが出ている。
    let tmp = fixture("kb_help_key");
    let mut hidden = Vec::new();
    for m in Mode::ALL {
        let (mut a, _g) = boot(&tmp, 80, 24, "");
        assert_eq!(reach(&mut a, m), m, "{}", m.name());
        let lines = hint_lines(&text(&buffer(&a)));
        let want: Vec<(Mode, Action)> = if m.takes_text() || m == Mode::InputNormal {
            let field = if m == Mode::InputNormal {
                Mode::Edit
            } else {
                m
            };
            let (ok, back) = match field {
                Mode::Palette => (Action::Run, Action::Close),
                _ => (Action::Commit, Action::Cancel),
            };
            vec![(field, ok), (field, back)]
        } else if m == Mode::Help {
            vec![(m, Action::Close)]
        } else {
            vec![(m, Action::Help)]
        };
        for (mm, x) in want {
            let Some(key) = a
                .keys
                .iter()
                .find(|b| b.mode == mm && b.action == x)
                .map(|b| b.key)
            else {
                panic!("{} に {} のキーが無い", mm.name(), x.name());
            };
            if !shows(&lines, key) {
                hidden.push(format!(
                    "{} の {}(`{key}`):\n{}",
                    m.name(),
                    x.name(),
                    lines.join("\n")
                ));
            }
        }
    }
    assert!(
        hidden.is_empty(),
        "80×24 で見えないキー:\n{}",
        hidden.join("\n")
    );
}

/// 全部の vim でない設定(通知の欄の条件だけ)。
const CONFIG_NO_VIM: &str =
    "[conditions.open]\nexpr = 'status != \"done\"'\n\n[[notices]]\ncond = \"open\"\n";

/// キーの名前(`key_name` の形)→ その名前になるキーの出来事。端末から来る出来事のどれからも作れない名前は、
/// 表に書いても押せない。
fn events() -> std::collections::HashMap<String, KeyEvent> {
    let mut codes: Vec<KeyCode> = (0x20u8..0x7f).map(|c| KeyCode::Char(c as char)).collect();
    codes.extend([
        KeyCode::Enter,
        KeyCode::Esc,
        KeyCode::Tab,
        KeyCode::BackTab,
        KeyCode::Backspace,
        KeyCode::Delete,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
    ]);
    codes.extend((1..=12).map(KeyCode::F));
    let mods = [
        KeyModifiers::NONE,
        KeyModifiers::SHIFT,
        KeyModifiers::CONTROL,
        KeyModifiers::ALT,
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        KeyModifiers::ALT | KeyModifiers::SHIFT,
    ];
    let mut out = std::collections::HashMap::new();
    for code in codes {
        for m in mods {
            let ev = KeyEvent::new(code, m);
            if let Some(n) = keymap::key_name(&ev) {
                out.entry(n).or_insert(ev);
            }
        }
    }
    out
}

/// 多くの端末で、ほかのキーと同じ信号になって見分けられないキー(Ctrl+Shift+字・Ctrl+i = Tab・Ctrl+m = Enter・
/// Ctrl+h = Backspace・Ctrl+[ = Esc)。
fn ambiguous(part: &str) -> bool {
    part.starts_with("Ctrl+Shift+") || ["Ctrl+i", "Ctrl+m", "Ctrl+h", "Ctrl+["].contains(&part)
}

/// 着いたモードで、そのモードの全部のキーを1つずつ送り、振り分けがキーの表の動作を受け取るか(受け取るだけで実行
/// しない)。届かないキーを「モード キー → 表の動作(届いた動作)」の形で返す。
fn unreachable_keys(a: &mut App, m: Mode, only: &[keymap::Binding]) -> Vec<String> {
    let ev = events();
    let mut out = Vec::new();
    let keys: Vec<keymap::Binding> = a.keys.iter().filter(|b| b.mode == m).cloned().collect();
    for b in keys
        .iter()
        .filter(|b| only.is_empty() || only.iter().any(|o| o.mode == b.mode && o.key == b.key))
    {
        a.prefix = None;
        a.applied.clear();
        a.dry = true;
        for part in b.key.split(' ') {
            match ev.get(part) {
                Some(e) => a.key(*e),
                None => out.push(format!("{} `{}`: 端末から送れない名前", m.name(), b.key)),
            }
        }
        a.dry = false;
        if a.applied.first() != Some(&b.action) {
            out.push(format!(
                "{} `{}` → {}(届いたのは {:?})",
                m.name(),
                b.key,
                b.action.name(),
                a.applied.iter().map(|x| x.name()).collect::<Vec<_>>()
            ));
        }
        assert_eq!(
            now(a),
            m,
            "{} `{}` を送ってモードが変わった",
            m.name(),
            b.key
        );
    }
    out
}

#[test]
fn test_every_default_key_reaches_its_action() {
    // [utest -> req~keyboard.reach-every-mode~1] 全部のモードで、キーの表の全部の既定のキーを実際に送ると、振り分けがその
    // キーの動作を受け取る(ほかの決まりに横取りされて押しても届かないキー・前置きとかぶって押せないキーが無い)。
    // vim モードのキー(表の `d d`・`p`・`.` と入力の欄のノーマルのモード)は vim モードの台帳で確かめる。
    let tmp = fixture("kb_every_key");
    let mut lost = Vec::new();
    let mut sent = 0;
    for m in Mode::ALL.into_iter().filter(|m| *m != Mode::InputNormal) {
        let (mut a, _g) = boot_with(&tmp, 120, 30, CONFIG_NO_VIM);
        assert_eq!(reach(&mut a, m), m, "{}", m.name());
        sent += a.keys.iter().filter(|b| b.mode == m).count();
        lost.extend(unreachable_keys(&mut a, m, &[]));
    }
    assert!(sent > 500, "送ったキーの数 {sent}");
    for m in [Mode::Table, Mode::InputNormal] {
        let (mut a, _g) = boot(&tmp, 120, 30, "");
        assert_eq!(reach(&mut a, m), m, "{}", m.name());
        let vim: Vec<keymap::Binding> = keymap::VIM_BINDINGS
            .iter()
            .filter(|b| b.mode == m)
            .cloned()
            .collect();
        lost.extend(unreachable_keys(&mut a, m, &vim));
    }
    assert!(
        lost.is_empty(),
        "押しても届かないキー:\n{}",
        lost.join("\n")
    );
}

#[test]
fn test_every_action_has_a_key_terminals_can_send() {
    // [utest -> req~keyboard.reach-every-mode~1] どのモードのどの動作にも、多くの端末で見分けて送れるキー
    // (`ambiguous` でない)が1つはある。Ctrl+Shift+Z のようなキーは、ほかのキーと並べて置くだけにする。
    let mut only_ambiguous = Vec::new();
    for b in keymap::defaults() {
        let any_ok = keymap::defaults()
            .filter(|x| x.mode == b.mode && x.action == b.action)
            .any(|x| !x.key.split(' ').any(ambiguous));
        if !any_ok {
            only_ambiguous.push(format!("{} {} `{}`", b.mode.name(), b.action.name(), b.key));
        }
    }
    assert!(
        only_ambiguous.is_empty(),
        "見分けて送れるキーの無い動作:\n{}",
        only_ambiguous.join("\n")
    );
}

#[test]
fn test_shadowed_key_is_reported() {
    // [utest -> req~keyboard.reach-every-mode~1] 表に書いても押せないキー(同じキーの先の行に横取りされる)は、
    // モードとキーを出して見つかる。表の画面の `j` の後ろに、頻度表を開く `j` の行を足して確かめる。
    let tmp = fixture("kb_shadow");
    let (mut a, _g) = boot_with(&tmp, 120, 30, CONFIG_NO_VIM);
    let mut shadow = a
        .keys
        .iter()
        .find(|b| b.mode == Mode::Table && b.action == Action::Freq)
        .cloned()
        .unwrap();
    shadow.key = "j";
    a.keys.push(shadow.clone());
    let lost = unreachable_keys(&mut a, Mode::Table, &[shadow]);
    assert!(
        lost.iter().any(|l| l.starts_with("table `j` → freq")),
        "{lost:?}"
    );
}
