//! 既定のキーの変更の台帳(keyboard.changes-ledger)と、前の版の既定のキー(keyboard.base-version・
//! keyboard.base-new-actions)。
//!
//! 台帳は、台帳の最初の版(`OLDEST`)の既定のキーの写し(`key_ledger/keys-0.8.tsv`・`key_ledger/vim-0.8.tsv`)からの
//! 変更を、版の順に1行ずつ持つ。写しに台帳を順に当てると今の既定のキー(`BINDINGS`・`VIM_BINDINGS`)になることを
//! 試験で確かめる(既定を変えて台帳に書き忘れると落ちる)。設定の `[keys] base` の版の既定のキーは、今の既定から、
//! その版より後の行を新しい順に戻して作る。

use super::keymap::{self, Action, Binding, Mode};
use mdgrid::i18n::Msg;
use std::collections::HashSet;

/// 既定のキーの版(`X.Y`)。既定のキーはパッチの版(0.9.1 など)では変えない(tbd~keyboard.base-version-form)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u32, pub u32);

impl Version {
    /// `"0.9"` と `"0.9.3"` を受け、どちらも 0.9 にする(tbd~keyboard.base-version-form)。読めなければ None。
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.trim().split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        match (parts.next(), parts.next()) {
            (None, _) => {}
            (Some(patch), None) if patch.parse::<u32>().is_ok() => {}
            _ => return None,
        }
        Some(Version(major, minor))
    }

    /// 今動いている mdgrid の版。
    pub fn current() -> Version {
        Version::parse(&current_text()).unwrap_or(OLDEST)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.0, self.1)
    }
}

/// 今動いている mdgrid の版の文字(`0.9.0`)。`MDGRID_VERSION` があればそれ(試験で版を固定する。`MDGRID_TODAY` と同じ)。
pub fn current_text() -> String {
    std::env::var("MDGRID_VERSION")
        .ok()
        .filter(|v| Version::parse(v).is_some())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

/// 台帳の最初の版(tbd~keyboard.base-oldest)。この版の既定のキーの写しを `key_ledger/` に置く。
pub const OLDEST: Version = Version(0, 8);

/// 台帳の1行: その版で、そのモードのそのキーの既定の動作が `before` から `after` に変わった(None はキーが無い)。
#[derive(Debug, Clone, Copy)]
pub struct Change {
    pub version: Version,
    /// vim モードのキー(`VIM_BINDINGS`)の変更か。
    pub vim: bool,
    pub mode: Mode,
    /// キーの名前(`key_name` の形。前置きのある並びは空白で区切る)。
    pub key: &'static str,
    pub before: Option<Action>,
    pub after: Option<Action>,
}

const fn added(version: Version, mode: Mode, key: &'static str, action: Action) -> Change {
    Change {
        version,
        vim: false,
        mode,
        key,
        before: None,
        after: Some(action),
    }
}

/// 既定のキーの変更の台帳(版の古い順)。既定のキーを変えたら、ここに1行ずつ足す(keyboard.changes-ledger)。
/// まだ出していない版の行は、次に出す版(既定のキーを変えるのはマイナーの版)で書く。
pub const LEDGER: &[Change] = &[
    // kanban.move-stay: 札を動かしても、選ぶ所は元のレーンに残る動かし方(空いていたキー)。
    added(Version(0, 9), Mode::Kanban, "<", Action::MoveCardLeftStay),
    added(Version(0, 9), Mode::Kanban, ">", Action::MoveCardRightStay),
    // keyboard.reach-every-mode: 画面の型のメニュー(ヘッダーのボタン)をキーでも開く。
    added(Version(0, 9), Mode::Table, "V", Action::ScreenMenu),
    added(Version(0, 9), Mode::Tree, "V", Action::ScreenMenu),
    added(Version(0, 9), Mode::Gantt, "V", Action::ScreenMenu),
    added(Version(0, 9), Mode::Kanban, "V", Action::ScreenMenu),
    added(Version(0, 9), Mode::Chart, "V", Action::ScreenMenu),
    added(Version(0, 9), Mode::Relations, "V", Action::ScreenMenu),
    // keyboard.help-key-shown: 文字を打たない窓のどれからもヘルプを開く。
    added(Version(0, 9), Mode::Menu, "?", Action::Help),
    added(Version(0, 9), Mode::Freq, "?", Action::Help),
    added(Version(0, 9), Mode::Sorts, "?", Action::Help),
    added(Version(0, 9), Mode::Drawer, "?", Action::Help),
    added(Version(0, 9), Mode::FilterWin, "?", Action::Help),
    added(Version(0, 9), Mode::ScreenMenu, "?", Action::Help),
    added(Version(0, 9), Mode::ColumnType, "?", Action::Help),
    added(Version(0, 9), Mode::Switch, "?", Action::Help),
    // keyboard.mouse-has-key: マウスで押せる所と同じ操作のキー(下の帯の知らせ・列の型の印・ほかの画面のヘッダーと
    // パンくず・関係マップのつながった行・引き出しと切り替えの一覧のあいだ)。
    added(Version(0, 9), Mode::Table, "E", Action::ProblemsOnly),
    added(Version(0, 9), Mode::Table, "r", Action::RoutineRuns),
    added(Version(0, 9), Mode::Table, "I", Action::AiProposals),
    added(Version(0, 9), Mode::Table, "t", Action::ColumnType),
    added(Version(0, 9), Mode::Tree, "O", Action::ViewSettings),
    added(Version(0, 9), Mode::Gantt, "o", Action::ViewSettings),
    added(Version(0, 9), Mode::Kanban, "o", Action::ViewSettings),
    added(Version(0, 9), Mode::Chart, "o", Action::ViewSettings),
    added(Version(0, 9), Mode::Relations, "o", Action::ViewSettings),
    added(Version(0, 9), Mode::Tree, "w", Action::WsDrawer),
    added(Version(0, 9), Mode::Gantt, "w", Action::WsDrawer),
    added(Version(0, 9), Mode::Kanban, "w", Action::WsDrawer),
    added(Version(0, 9), Mode::Chart, "w", Action::WsDrawer),
    added(Version(0, 9), Mode::Relations, "w", Action::WsDrawer),
    added(Version(0, 9), Mode::Tree, "a", Action::NewNote),
    added(Version(0, 9), Mode::Gantt, "a", Action::NewNote),
    added(Version(0, 9), Mode::Kanban, "a", Action::NewNote),
    added(Version(0, 9), Mode::Chart, "A", Action::NewNote),
    added(Version(0, 9), Mode::Relations, "Tab", Action::NextSection),
    added(Version(0, 9), Mode::Drawer, "W", Action::WsSwitch),
    added(Version(0, 9), Mode::Switch, "w", Action::WsDrawer),
    // keyboard.changes-notice: 既定のキーの変更の知らせと一覧の窓。
    added(Version(0, 9), Mode::KeyChanges, "Enter", Action::Close),
    added(Version(0, 9), Mode::KeyChanges, "Esc", Action::Close),
    added(Version(0, 9), Mode::KeyChanges, "q", Action::Close),
    added(Version(0, 9), Mode::KeyChanges, "j", Action::Down),
    added(Version(0, 9), Mode::KeyChanges, "Down", Action::Down),
    added(Version(0, 9), Mode::KeyChanges, "k", Action::Up),
    added(Version(0, 9), Mode::KeyChanges, "Up", Action::Up),
    added(Version(0, 9), Mode::KeyChanges, "?", Action::Help),
    // screen.note-column-key-width・screen.auto-width: ノートの欄の幅と、幅を自動に戻すキー(空いていたキー)。
    // tree.move-row-pick・tree.reorder-move: 木の画面で行を移す・並べ替える。
    added(Version(0, 11), Mode::Tree, "m", Action::TreeMoveRow),
    added(Version(0, 11), Mode::Tree, "K", Action::MoveItemUp),
    added(Version(0, 11), Mode::Tree, "Shift+Up", Action::MoveItemUp),
    added(Version(0, 11), Mode::Tree, "J", Action::MoveItemDown),
    added(
        Version(0, 11),
        Mode::Tree,
        "Shift+Down",
        Action::MoveItemDown,
    ),
    added(Version(0, 11), Mode::Tree, "u", Action::Undo),
    added(Version(0, 11), Mode::Tree, "Ctrl+z", Action::Undo),
    added(Version(0, 11), Mode::Tree, "U", Action::Redo),
    added(Version(0, 11), Mode::Tree, "Ctrl+r", Action::Redo),
    added(Version(0, 11), Mode::Tree, "Ctrl+s", Action::Save),
    added(Version(0, 11), Mode::Table, "{", Action::NarrowerNote),
    added(Version(0, 11), Mode::Table, "}", Action::WiderNote),
    added(Version(0, 11), Mode::Table, "=", Action::AutoWidth),
    // navigation.fold-all: 全部畳む・全部開く(空いていたキー)。
    added(Version(0, 11), Mode::Table, "_", Action::FoldAll),
    // navigation.detail-next-note: 詳細の表示のまま次・前のノートへ(空いていたキー)。
    // screen.settings-apply-key: ビューの設定の「反映」のキー(空いていたキー)。
    added(
        Version(0, 11),
        Mode::Settings,
        "Ctrl+s",
        Action::ApplySettings,
    ),
    added(Version(0, 11), Mode::Detail, "l", Action::NextNote),
    added(Version(0, 11), Mode::Detail, "Right", Action::NextNote),
    added(Version(0, 11), Mode::Detail, "h", Action::PrevNote),
    added(Version(0, 11), Mode::Detail, "Left", Action::PrevNote),
    // navigation.filter-stack: 絞り込みを1段戻す(空いていたキー)。
    added(Version(0, 11), Mode::Table, "Ctrl+o", Action::FilterBack),
];

/// `base` の版の既定のキー。
#[derive(Debug, Clone, Default)]
pub struct Defaults {
    /// `base` の版の既定のキー(keyboard.base-version)に、その版より後に足した動作のうち、既定のキーが `base` の版の
    /// 割り当てとぶつからないものを足した表(keyboard.base-new-actions)。
    pub keys: Vec<Binding>,
    /// `base` の版より後に足した動作のうち、どの既定のキーも `base` の版の割り当てとぶつかってキーの付かないもの
    /// (今の版の既定のキーの行のまま)。キーでは引かず、パレットとヘルプに出す。
    pub keyless: Vec<Binding>,
}

/// `base` の版の既定のキーの表(`vim` なら vim モードのキーも)。
pub fn defaults_for(base: Version, vim: bool) -> Defaults {
    let mut out = rewind(keymap::BINDINGS, LEDGER, base, false);
    if vim {
        let more = rewind(keymap::VIM_BINDINGS, LEDGER, base, true);
        out.keys.extend(more.keys);
        out.keyless.extend(more.keyless);
    }
    out
}

/// 今の既定の表 `now` から、`base` より後の台帳 `ledger` の行を新しい順に戻し、`base` の版より後に足した動作を、
/// ぶつからないキーにだけ足す。
pub(crate) fn rewind(now: &[Binding], ledger: &[Change], base: Version, vim: bool) -> Defaults {
    let mut keys = now.to_vec();
    for c in ledger
        .iter()
        .rev()
        .filter(|c| c.vim == vim && c.version > base)
    {
        keys.retain(|b| !(b.mode == c.mode && b.key == c.key));
        if let Some(b) = c.before.and_then(|a| like(c.mode, c.key, a)) {
            keys.push(b);
        }
    }
    let had: HashSet<(Mode, Action)> = keys.iter().map(|b| (b.mode, b.action)).collect();
    let mut keyless: Vec<Binding> = Vec::new();
    for b in now.iter().filter(|b| !had.contains(&(b.mode, b.action))) {
        if clashes(&keys, b.mode, b.key) {
            keyless.push(b.clone());
        } else {
            keys.push(b.clone());
        }
    }
    // 1つでもキーの付いた動作は、キーの無い一覧に出さない。
    keyless.retain(|k| {
        !keys
            .iter()
            .any(|b| b.mode == k.mode && b.action == k.action)
    });
    keyless.dedup_by(|a, b| a.mode == b.mode && a.action == b.action);
    Defaults { keys, keyless }
}

/// 前の版の `(mode, key) → action` の行。表示名と節は、今の表の同じモードの同じ動作(無ければほかのモードの同じ動作)から。
fn like(mode: Mode, key: &'static str, action: Action) -> Option<Binding> {
    let same = keymap::defaults().find(|b| b.mode == mode && b.action == action);
    let any = || keymap::defaults().find(|b| b.action == action);
    same.or_else(any).map(|b| Binding {
        mode,
        key,
        ..b.clone()
    })
}

/// `key` が、表の `mode` のキーと同じか、前置きとしてぶつかるか(`g` と `g g`)。
pub fn clashes(table: &[Binding], mode: Mode, key: &str) -> bool {
    let starts = |long: &str, short: &str| {
        long.strip_prefix(short)
            .is_some_and(|rest| rest.starts_with(' '))
    };
    table
        .iter()
        .any(|b| b.mode == mode && (b.key == key || starts(b.key, key) || starts(key, b.key)))
}

/// 設定の `[keys] base` の版を読む(keyboard.base-version)。読めない版と今の版より新しい版は、警告して None
/// (今の版の既定で動く)。台帳の最初の版より前の版は、警告して最初の版(tbd~keyboard.base-oldest)。
pub fn resolve_base(text: &str) -> (Option<Version>, Option<String>) {
    let now = Version::current();
    match Version::parse(text) {
        None => (None, Some(Msg::KeysBaseUnreadable.fill(&[&text]))),
        Some(v) if v > now => (None, Some(Msg::KeysBaseNewer.fill(&[&text, &now]))),
        Some(v) if v < OLDEST => (
            Some(OLDEST),
            Some(Msg::KeysBaseTooOld.fill(&[&text, &OLDEST])),
        ),
        Some(v) => (Some(v), None),
    }
}

/// keyboard.changes-notice: `last` の版より後で `now` の版までに変わった既定のキー(台帳の順)。設定で自分のキーを
/// 書いた `(モード, キー)`(`own`)は、効いているキーが変わらないので除く。vim モードの行は `vim` のときだけ。
pub fn changed_since(
    last: Version,
    now: Version,
    vim: bool,
    own: &[(Mode, String)],
) -> Vec<Change> {
    LEDGER
        .iter()
        .filter(|c| c.version > last && c.version <= now && (vim || !c.vim))
        .filter(|c| !own.iter().any(|(m, k)| *m == c.mode && k == c.key))
        .copied()
        .collect()
}

#[cfg(test)]
#[path = "test_key_ledger.rs"]
mod tests;
