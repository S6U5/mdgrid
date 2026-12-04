//! 既定のキーの変更の知らせ(keyboard.changes-notice)と、パレットから開く既定のキーの変更の一覧。
//!
//! 既定のキーが変わった版を初めて起動したとき、前に起動した版より後で変わったキーと、前の版のキーのまま使う書き方
//! (`[keys] base = "<前の版>"`)を、起動した画面の上の窓で一度だけ出す(tbd~keyboard.changes-notice-place。Esc か
//! Enter で閉じる)。前に起動した版は、見た目の状態と同じ置き場の `version` に書く。記録が無ければ初めての起動として
//! 知らせない。`base` を書いた人と、変わったキーを全部自分で書いた人にも知らせない(効いているキーは変わらない)。
//! 同じ窓を、パレットのコマンド(`key_changes`)から開いて、台帳の全部の変更を見られる(キーだけで着けるように)。

use super::app::App;
use super::key_ledger::{self, Change, Version};
use super::keymap::{self, Action, Mode};
use super::popup;
use super::width::{fit, width, Align};
use mdgrid::config::Config;
use mdgrid::i18n::Msg;
use ratatui::style::Style;
use ratatui::text::Line;
use std::path::Path;

/// 前に起動した版を書くファイル(見た目の状態の置き場の中)。
const VERSION_FILE: &str = "version";

/// 開いている知らせ・一覧の窓。
#[derive(Debug, Clone)]
pub(crate) struct KeyChanges {
    /// 閉じたら戻るモード。
    pub from: Mode,
    /// 起動の知らせなら前に起動した版(戻す書き方に出す)。パレットから開いた一覧なら None。
    pub last: Option<Version>,
    /// 今の版(題に出す)。
    pub now: Version,
    pub changes: Vec<Change>,
    /// 中身の一番上に見せる行。
    pub top: usize,
}

/// 置き場の `version` から前に起動した版を読み、今の版を書く。記録が無い・読めなければ None。
pub(crate) fn remember_version(dir: &Path) -> Option<Version> {
    let file = dir.join(VERSION_FILE);
    let last = mdgrid::textfile::read_text(&file)
        .ok()
        .and_then(|t| Version::parse(t.trim()));
    let now = key_ledger::current_text();
    let same = mdgrid::textfile::read_text(&file).is_ok_and(|t| t.trim() == now);
    if !same && std::fs::create_dir_all(dir).is_ok() {
        // 書けなくても起動は続ける(次の起動でもう一度知らせるだけ)。
        let _ = std::fs::write(&file, format!("{now}\n"));
    }
    last
}

/// 設定の `[keys.<モード>]` に書いた (モード, キー)。読めない行は飛ばす(警告は割り当て直しが出す)。
fn own_keys(c: &Config) -> Vec<(Mode, String)> {
    c.keys
        .iter()
        .filter_map(|(m, k, _)| Some((Mode::by_name(m)?, keymap::parse_key(k).ok()?)))
        .collect()
}

/// 窓の中身の行: 前の版のキーのまま使う書き方(いつも見えるように先頭)と、版ごとの見出しと変わったキーの行
/// (モードとキーの欄をそろえる)。
fn body(kc: &KeyChanges) -> Vec<String> {
    let mut out = vec![
        match kc.last {
            Some(v) => Msg::KeyChangesHowBack.fill(&[&v]),
            None => Msg::KeyChangesHowBackAny.text().to_string(),
        },
        String::new(),
    ];
    let mode_w = kc
        .changes
        .iter()
        .map(|c| width(c.mode.label()))
        .max()
        .unwrap_or(0);
    let key_w = kc
        .changes
        .iter()
        .map(|c| width(&keymap::display(c.key)))
        .max()
        .unwrap_or(0);
    let mut version = None;
    for c in &kc.changes {
        if version != Some(c.version) {
            version = Some(c.version);
            out.push(Msg::KeyChangesVersion.fill(&[&c.version]));
        }
        let name = |a: Option<Action>| {
            a.map_or_else(
                || Msg::KeyChangesNone.text().to_string(),
                |a| label(c.mode, a),
            )
        };
        out.push(format!(
            "  {}  {}  {} → {}",
            fit(c.mode.label(), mode_w, Align::Left),
            fit(&keymap::display(c.key), key_w, Align::Left),
            name(c.before),
            name(c.after)
        ));
    }
    if kc.changes.is_empty() {
        out.push(Msg::KeyChangesEmpty.text().to_string());
    }
    out
}

/// 動作の表示名(そのモードの既定の表の名前。無ければほかのモードの名前、それも無ければ動作の名前)。
fn label(mode: Mode, action: Action) -> String {
    keymap::defaults()
        .find(|b| b.mode == mode && b.action == action)
        .or_else(|| keymap::defaults().find(|b| b.action == action))
        .map_or_else(|| action.name().to_string(), |b| b.text().to_string())
}

fn title(kc: &KeyChanges) -> String {
    match kc.last {
        Some(v) => Msg::KeyChangesTitleSince.fill(&[&v, &kc.now]),
        None => Msg::KeyChangesTitle.text().to_string(),
    }
}

/// 下の縁のキー(screen.window-key-hints)。
fn hints(app: &App) -> Vec<popup::KeyHint> {
    popup::key_hints(
        app,
        Mode::KeyChanges,
        &[
            (Action::Close, None),
            (Action::Down, None),
            (Action::Help, None),
        ],
    )
}

/// 窓の置き場所と大きさ。
struct Geom {
    x: usize,
    top: usize,
    iw: usize,
    vis: usize,
}

fn window(app: &App) -> Option<Geom> {
    let kc = app.key_changes.as_ref()?;
    let (sw, limit) = popup::screen(app);
    let lines = body(kc);
    let want = lines
        .iter()
        .map(|l| width(l))
        .chain(std::iter::once(width(&title(kc)) + 4))
        .max()
        .unwrap_or(10)
        + 2;
    let iw = popup::widen_for_hints(want + 2, popup::hints_width(&hints(app)), sw).min(sw);
    if iw < 12 {
        return None;
    }
    let ay = super::bands::head_y(app) as usize;
    let popup::Place { top, vis } = popup::place(ay, lines.len(), limit)?;
    Some(Geom {
        x: (sw - iw) / 2,
        top,
        iw,
        vis,
    })
}

impl App {
    /// keyboard.changes-notice: 起動のとき、前に起動した版より後で変わった既定のキーがあれば知らせる。
    pub(crate) fn notice_key_changes(&mut self, state_dir: Option<&Path>, c: &Config) {
        if let Some(last) = state_dir.and_then(remember_version) {
            self.notice_since(last, Version::current(), c);
        }
    }

    /// 前に起動した版 `last` から今の版 `now` までに変わった既定のキーを知らせる(`base` を書いた・全部自分で書いた
    /// ときは知らせない)。
    pub(crate) fn notice_since(&mut self, last: Version, now: Version, c: &Config) {
        if c.keys_base.is_some() {
            return;
        }
        let changes = key_ledger::changed_since(last, now, c.vim, &own_keys(c));
        if changes.is_empty() {
            return;
        }
        self.key_changes = Some(KeyChanges {
            from: self.mode,
            last: Some(last),
            now,
            changes,
            top: 0,
        });
        self.set_mode(Mode::KeyChanges);
    }

    /// パレットから: 台帳の全部の変更を並べる。
    pub(crate) fn open_key_changes(&mut self) {
        self.key_changes = Some(KeyChanges {
            from: self.mode,
            last: None,
            now: Version::current(),
            changes: key_ledger::LEDGER.to_vec(),
            top: 0,
        });
        if window(self).is_none() {
            self.key_changes = None;
            self.message = Some(Msg::ScreenMenuNoRoom.text().into());
            return;
        }
        self.set_mode(Mode::KeyChanges);
    }

    pub(crate) fn close_key_changes(&mut self) {
        let back = self.key_changes.take().map_or(Mode::Table, |k| k.from);
        self.set_mode(back);
    }

    /// 知らせ・一覧の窓のモードの動作。
    pub(crate) fn key_changes_action(&mut self, action: Action) {
        let vis = window(self).map_or(1, |g| g.vis);
        let Some(kc) = self.key_changes.as_mut() else {
            return self.set_mode(Mode::Table);
        };
        let max = body(kc).len().saturating_sub(vis);
        match action {
            Action::Close => self.close_key_changes(),
            Action::Down => kc.top = (kc.top + 1).min(max),
            Action::Up => kc.top = kc.top.saturating_sub(1),
            Action::Help => self.open_help(),
            _ => {}
        }
    }

    /// 窓の上のクリック: 下の縁のキーはそのキーと同じ、窓の外は閉じる。
    pub(crate) fn key_changes_click(&mut self, x: u16, y: u16) {
        let Some(g) = window(self) else {
            return self.close_key_changes();
        };
        if let Some(dx) = popup::on_bottom(x, y, g.x, g.iw, g.top + g.vis + 1) {
            if let Some(a) = popup::hint_at(&hints(self), g.iw - 2, "", dx) {
                self.key_changes_action(a);
            }
            return;
        }
        if popup::hit(x, y, g.x, g.top, g.iw, g.vis).is_none() {
            self.close_key_changes();
        }
    }
}

/// 窓を重ねる(下の帯より上の行に)。どの画面の型の描画からも呼ぶ。
pub(crate) fn overlay(app: &App, lines: &mut [Line<'static>], w: usize) {
    if app.mode != Mode::KeyChanges {
        return;
    }
    let (Some(kc), Some(g)) = (app.key_changes.as_ref(), window(app)) else {
        return;
    };
    let tw = g.iw - 2;
    let fr = popup::frame(app);
    let mut out: Vec<(String, Style)> =
        vec![(popup::top_edge(fr, &title(kc), tw), Style::default())];
    for l in body(kc).into_iter().skip(kc.top).take(g.vis) {
        out.push((
            fr.side(&fit(&format!(" {l}"), tw, Align::Left)),
            Style::default(),
        ));
    }
    out.push((
        popup::bottom_hints(fr, tw, "", &hints(app)),
        Style::default(),
    ));
    popup::blit(app, lines, g.x, g.top, g.iw, w, out);
}

#[cfg(test)]
#[path = "test_key_notice.rs"]
mod tests;
