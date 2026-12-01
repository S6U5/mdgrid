//! 関係マップの画面(REL-7・REL-8・REL-9。`impl App` の続き): ワークスペースの表(登録した表と今の表)の箱と、
//! つながりの矢印。表の画面とは別の画面の型(SC-9)で、上の端のタブとキー `R` で切り替える。
//!
//! 段組み(REL-9): 幅 120 以上は 左の表の一覧・真ん中のマップ・右の詳細、80 以上はマップと右の詳細、80 未満は
//! 表とつながりの一覧の文字だけ。高さ 30 以上なら下につながった行。窓はどれも枠と題を持つ(SR-32)。
//! 色はモダンな見た目(SR-33)のときだけ。classic と色なしでは、選んだものを `>` と太字で示す(SR-15)。

use super::app::App;
use super::keymap::{Action, Mode};
use super::look::Look;
use super::popup::{self, Frame};
use super::width::{fit, sanitize, width, Align};
use mdgrid::i18n::Msg;
use mdgrid::places::Place;
use mdgrid::relations::{self, Table};
use mdgrid::relmap::{self, Cell, Link, Map, Mark, Role, TableInfo};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use std::collections::HashMap;

/// 関係マップの状態(開いたときに読んだ表とつながり)。
pub(crate) struct RelMap {
    pub infos: Vec<TableInfo>,
    pub links: Vec<Link>,
    pub map: Map,
    /// 選んだ表(infos の添字)。
    pub sel: usize,
    /// 選んだつながり(links の添字。選んだ表に関わるものだけを ←→ で回る)。
    pub link: Option<usize>,
    /// keyboard.mouse-has-key: 下のつながった行の欄へ Tab で移ったとき、選んでいる行(選んだつながりの組の添字)。
    pub row: Option<usize>,
    /// 表ごと(infos の添字)の列の名前(キー → 見せる名前。base-view.display-name-everywhere)。
    titles: Vec<HashMap<String, String>>,
}

impl RelMap {
    /// 選んだ表に関わるつながり(元か行き先)。
    fn links_of(&self, t: usize) -> Vec<usize> {
        let name = &self.infos[t].name;
        (0..self.links.len())
            .filter(|&k| &self.links[k].from == name || &self.links[k].to == name)
            .collect()
    }

    /// 表 `t`(infos の添字)の列 `col` の見せる名前(その表の displayName。無ければキーのまま)。
    fn title(&self, t: usize, col: &str) -> String {
        self.titles
            .get(t)
            .and_then(|m| m.get(col))
            .cloned()
            .unwrap_or_else(|| col.to_string())
    }

    /// 名前 `table` の表の列 `col` の見せる名前。
    fn title_of(&self, table: &str, col: &str) -> String {
        match self.infos.iter().position(|i| i.name == table) {
            Some(t) => self.title(t, col),
            None => col.to_string(),
        }
    }
}

/// 段組みの形(REL-9)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Panes {
    /// 左の一覧・マップ・右の詳細。
    Three,
    /// マップと右の詳細。
    Two,
    /// 一覧の文字だけ。
    One,
}

/// 幅で段組みを決める。
pub(crate) fn panes(w: usize) -> Panes {
    if w >= 120 {
        Panes::Three
    } else if w >= 80 {
        Panes::Two
    } else {
        Panes::One
    }
}

/// 段組みの寸法(描画とクリックの判定で同じものを使う)。窓の (左の桁, 幅)。上の窓は1行目から top_h 行。
struct Geo {
    panes: Panes,
    list: Option<(usize, usize)>,
    map: (usize, usize),
    detail: Option<(usize, usize)>,
    top_h: usize,
    linked_h: usize,
}

fn geo(w: usize, h: usize) -> Geo {
    let body_h = h.saturating_sub(3);
    let panes = panes(w);
    // 下につながった行(高さがあれば)。
    let linked_h = if body_h >= 27 && panes != Panes::One {
        8
    } else {
        0
    };
    let top_h = body_h - linked_h;
    let (list, map, detail) = match panes {
        Panes::Three => {
            let (lw, dw) = (26, 34);
            (Some((0, lw)), (lw, w - lw - dw), Some((w - dw, dw)))
        }
        Panes::Two => {
            let dw = 26;
            (None, (0, w - dw), Some((w - dw, dw)))
        }
        Panes::One => (None, (0, w), None),
    };
    Geo {
        panes,
        list,
        map,
        detail,
        top_h,
        linked_h,
    }
}

/// 1つの段組みの一覧のずらし(行)。選んでいるつながり(無ければ表)の行が、高さ `h` の窓に入るように。
/// 一覧は表の行・空きの行・つながりの行の順(one_body)。
fn one_scroll(rm: &RelMap, h: usize) -> usize {
    let target = match rm.link {
        Some(k) => rm.infos.len() + 1 + k,
        None => rm.sel,
    };
    (target + 1).saturating_sub(h.max(1))
}

/// 盤のずらし(選んだ表の箱が見えるように)。`w`・`h` は盤の窓の中の大きさ。
fn map_offset(rm: &RelMap, w: usize, h: usize) -> (usize, usize) {
    let b = rm.map.boxes.get(rm.sel).copied();
    let ox = match b {
        Some(b) if b.x + b.w > w => (b.x + b.w).saturating_sub(w).min(b.x.saturating_sub(1)),
        _ => 0,
    };
    let oy = match b {
        Some(b) if b.y + b.h > h => (b.y + b.h).saturating_sub(h).min(b.y),
        _ => 0,
    };
    (ox, oy)
}

impl App {
    /// REL-12: 関係マップのクリック。表は1回目で選び、選んだ表をもう一度で開く。つながりは選ぶ。
    /// つながった行はその元のノートを開く。枠や空きは何もしない。
    pub(crate) fn relmap_click(&mut self, x: u16, y: u16) {
        let (w, h) = (
            self.size.0.saturating_sub(1) as usize,
            self.size.1.saturating_sub(1) as usize,
        );
        let Some(rm) = self.relmap.as_ref() else {
            return;
        };
        // SR-1・CE-25: ヘッダーの上の余白と、ヘッダーの下の帯の上の余白の分だけ、画面の行を関係マップの行に直す。
        let off = super::bands::top_rows(self) + super::bands::bar_padding(self);
        let Some(y) = (y as usize).checked_sub(off) else {
            return;
        };
        let h = h.saturating_sub(off);
        let g = geo(w, h);
        let x = x as usize;
        // 窓の中の (桁, 行)。枠の上なら None。
        let inner = |left: usize, pw: usize, top: usize, ph: usize| -> Option<(usize, usize)> {
            (x > left && x + 1 < left + pw && y > top && y + 1 < top + ph)
                .then(|| (x - left - 1, y - top - 1))
        };
        enum Hit {
            Table(usize),
            Link(usize),
            Note(std::path::PathBuf),
        }
        let mut hit = None;
        if let Some((_, r)) = g.list.and_then(|(l, pw)| inner(l, pw, 1, g.top_h)) {
            hit = (r < rm.infos.len()).then_some(Hit::Table(r));
        } else if let Some((cx, r)) = inner(g.map.0, g.map.1, 1, g.top_h) {
            if g.panes == Panes::One {
                let r = r + one_scroll(rm, g.top_h.saturating_sub(2));
                let n = rm.infos.len();
                hit = if r < n {
                    Some(Hit::Table(r))
                } else if r > n && r - n - 1 < rm.links.len() {
                    Some(Hit::Link(r - n - 1))
                } else {
                    None
                };
            } else {
                let (ox, oy) = map_offset(rm, g.map.1.saturating_sub(2), g.top_h.saturating_sub(2));
                let (mx, my) = (ox + cx, oy + r);
                let row = rm.map.cells.get(my);
                // 幅2の文字の右半分は、左のセル。
                let c = row.and_then(|row| match row.get(mx) {
                    Some(c) if c.ch == '\u{0}' && mx > 0 => row.get(mx - 1),
                    c => c,
                });
                hit = match c {
                    Some(c) if c.table.is_some() => c.table.map(Hit::Table),
                    Some(c) => c.link.map(Hit::Link),
                    None => None,
                };
            }
        } else if g.linked_h > 0 {
            if let Some((_, r)) = inner(0, w, 1 + g.top_h, g.linked_h) {
                let r = r + linked_top(rm, g.linked_h.saturating_sub(2));
                hit = rm
                    .link
                    .and_then(|k| rm.links[k].pairs.get(r))
                    .map(|(a, _)| Hit::Note(a.clone()));
            }
        }
        match hit {
            Some(Hit::Table(t)) if t == rm.sel => self.relmap_open_table(),
            Some(Hit::Table(t)) => {
                let rm = self.relmap.as_mut().expect("relmap");
                rm.sel = t;
                rm.link = rm.links_of(t).first().copied();
            }
            Some(Hit::Link(k)) => {
                let rm = self.relmap.as_mut().expect("relmap");
                if !rm.links_of(rm.sel).contains(&k) {
                    let from = &rm.links[k].from;
                    if let Some(t) = rm.infos.iter().position(|i| &i.name == from) {
                        rm.sel = t;
                    }
                }
                rm.link = Some(k);
            }
            Some(Hit::Note(note)) => {
                self.relmap = None;
                self.set_mode(Mode::Table);
                self.open_note(&note);
            }
            None => {}
        }
    }

    /// REL-7: 関係マップを開く(ワークスペースの表を読んで並べる)。今の表を選ぶ。
    pub(crate) fn open_relmap(&mut self) {
        // SC-17: 行がノートでない表(CSV など)からは開かない(クリックの道もここで断る)。
        if !self.src.notes() {
            self.message = Some(Msg::CsvNoteOnly.text().into());
            return;
        }
        let tables = self.workspace_tables_now();
        if tables.is_empty() {
            self.message = Some(Msg::RelMapNoTables.into());
            return;
        }
        let (infos, links, mut marks) = relmap::read_marked(&tables);
        // 今の表を含む箱(いちばん深いもの)を選ぶ。
        let here = self.current_table_dir().and_then(|d| {
            infos
                .iter()
                .enumerate()
                .filter(|(_, t)| d.starts_with(&t.dir))
                .max_by_key(|(_, t)| t.dir.components().count())
                .map(|(i, _)| i)
        });
        if let Some(i) = here {
            self.current_marks(&infos[i], &mut marks[i]);
        }
        let sel = here.unwrap_or(0);
        let ascii = popup::frame(self) == popup::ASCII;
        // relations.map-column-types: 箱の列の印は、色や部品の設定によらず字で出す(cell-view.not-color-only)。
        let mark = |t: usize, c: &str| {
            marks
                .get(t)
                .and_then(|m| m.iter().find(|(x, _)| x == c))
                .map(|(_, m)| mark_text(self, *m).to_string())
        };
        // base-view.display-name-everywhere: 箱と詳細の列の名前は、その列のある表の displayName。
        let titles: Vec<HashMap<String, String>> = infos
            .iter()
            .map(|info| {
                let ts = self.titles_of(&Table {
                    name: info.name.clone(),
                    dir: info.dir.clone(),
                });
                let from_links = links
                    .iter()
                    .filter(|l| l.from == info.name)
                    .map(|l| &l.column);
                info.columns
                    .iter()
                    .chain(from_links)
                    .map(|c| (c.clone(), self.title_in(&ts, c)))
                    .collect()
            })
            .collect();
        let title = |t: usize, c: &str| {
            titles
                .get(t)
                .and_then(|m| m.get(c))
                .cloned()
                .unwrap_or_else(|| c.to_string())
        };
        let map = relmap::layout_titled(&infos, &links, ascii, &mark, &title);
        self.leave_screens();
        let mut rm = RelMap {
            infos,
            links,
            map,
            sel,
            link: None,
            row: None,
            titles,
        };
        rm.link = rm.links_of(sel).first().copied();
        self.relmap = Some(rm);
        self.set_mode(Mode::Relations);
    }

    /// relations.map-column-types: 今の表の列の印を、列の見出しと同じに設定で決めた型(`[types]`)と札にした列
    /// (`[look.columns]` の chip)で直す。リンクの列の印はそのまま(つながりの元の列を見分けるため)。
    fn current_marks(&self, info: &TableInfo, marks: &mut Vec<(String, Mark)>) {
        for c in &info.columns {
            let at = marks.iter().position(|(x, _)| x == c);
            let now = at.map(|i| marks[i].1);
            if now == Some(Mark::Link) {
                continue;
            }
            let set = self.prof.resolved.types.get(c).copied();
            let text = set.map_or(matches!(now, None | Some(Mark::Select)), |k| {
                k == mdgrid::types::Kind::Text
            });
            let want = if text && self.cells.forced_chip(c) {
                Some(Mark::Select)
            } else {
                match set {
                    Some(mdgrid::types::Kind::Text) => now.filter(|m| *m == Mark::Select),
                    Some(k) => Mark::of_kind(k),
                    None => now,
                }
            };
            match (at, want) {
                (Some(i), Some(m)) => marks[i].1 = m,
                (Some(i), None) => {
                    marks.remove(i);
                }
                (None, Some(m)) => marks.push((c.clone(), m)),
                (None, None) => {}
            }
        }
    }

    /// ワークスペースの表(登録した表と今の表)を今読む。
    pub(crate) fn workspace_tables_now(&self) -> Vec<Table> {
        let mut out = self.with_current_table(
            self.link_places()
                .iter()
                .map(|p| Table::new(&p.name, &p.path))
                .collect(),
        );
        // 箱とつながりは名前で結ぶので、同じ名前(フォルダの Tasks と Tasks.base など)は番号で分ける。
        for i in 1..out.len() {
            let base = out[i].name.clone();
            let mut k = 2;
            while out[..i].iter().any(|t| t.name == out[i].name) {
                out[i].name = format!("{base} ({k})");
                k += 1;
            }
        }
        out
    }

    /// 関係マップの動作。
    pub(crate) fn relmap_action(&mut self, action: Action) {
        let Some(rm) = self.relmap.as_mut() else {
            return self.set_mode(Mode::Table);
        };
        let n = rm.infos.len();
        // keyboard.mouse-has-key: つながった行の欄では、↑↓ で行を選び、Enter でその行の元のノートを開く(クリックと同じ)。
        if let Some(r) = rm.row {
            let len = rm.link.map_or(0, |k| rm.links[k].pairs.len());
            match action {
                Action::Up => return rm.row = Some(r.saturating_sub(1)),
                Action::Down => return rm.row = Some((r + 1).min(len.saturating_sub(1))),
                Action::NextSection | Action::PrevSection => return rm.row = None,
                Action::Run => {
                    let note = rm
                        .link
                        .and_then(|k| rm.links[k].pairs.get(r))
                        .map(|(a, _)| a.clone());
                    if let Some(note) = note {
                        self.relmap = None;
                        self.set_mode(Mode::Table);
                        self.open_note(&note);
                    }
                    return;
                }
                _ => rm.row = None,
            }
        }
        let Some(rm) = self.relmap.as_mut() else {
            return self.set_mode(Mode::Table);
        };
        match action {
            // keyboard.mouse-has-key: Tab で下のつながった行の欄へ移る(行の無いつながりでは移らない)。
            Action::NextSection | Action::PrevSection => {
                let has = rm.link.is_some_and(|k| !rm.links[k].pairs.is_empty());
                if has {
                    rm.row = Some(0);
                }
            }
            Action::Up | Action::Down => {
                if n > 0 {
                    rm.sel = if action == Action::Up {
                        (rm.sel + n - 1) % n
                    } else {
                        (rm.sel + 1) % n
                    };
                    rm.link = rm.links_of(rm.sel).first().copied();
                }
            }
            Action::Left | Action::Right => {
                let ls = rm.links_of(rm.sel);
                if !ls.is_empty() {
                    let at = rm
                        .link
                        .and_then(|k| ls.iter().position(|x| *x == k))
                        .unwrap_or(0);
                    let m = ls.len();
                    let next = if action == Action::Left {
                        (at + m - 1) % m
                    } else {
                        (at + 1) % m
                    };
                    rm.link = Some(ls[next]);
                }
            }
            Action::Run => self.relmap_open_table(),
            Action::NewNote => self.relmap_new_note(),
            Action::Close | Action::RelationMap => {
                self.relmap = None;
                self.set_mode(Mode::Table);
            }
            Action::Help => self.open_help(),
            Action::Palette => self.open_palette(),
            // パレットから選んだ関係マップに無い動作は、表の画面に戻ってする(ほかの画面の型と同じ)。
            a => {
                self.relmap = None;
                self.set_mode(Mode::Table);
                self.apply(a);
            }
        }
    }

    /// CE-25: 関係マップの「+ 新規」: 選んでいる表を開いて、その表で名前の欄を出す。今の表ならすぐ、
    /// ほかの表なら開き直したあと(src/main.rs)。
    fn relmap_new_note(&mut self) {
        if self.readonly {
            self.message = Some(super::startup::READONLY.into());
            return;
        }
        self.relmap_open_table();
        if self.switch_to.is_some() {
            self.switch_new_note = true;
        } else if self.mode == Mode::Table {
            self.start_new_note();
        }
    }

    /// 選んだ表を開く: 今の表なら表の画面に戻る。ほかの表は、登録した表(無ければそのフォルダ)へ移る。
    fn relmap_open_table(&mut self) {
        let Some(rm) = self.relmap.as_ref() else {
            return;
        };
        let t = rm.infos[rm.sel].clone();
        if self.current_table_dir().as_ref() == Some(&t.dir) {
            self.relmap = None;
            self.set_mode(Mode::Table);
            return;
        }
        let place = self
            .link_places()
            .into_iter()
            .find(|p| Table::new(&p.name, &p.path).dir == t.dir)
            .unwrap_or_else(|| Place {
                name: t.name.clone(),
                group: String::new(),
                path: t.dir.clone(),
                view: None,
            });
        self.relmap = None;
        self.set_mode(Mode::Table);
        self.switch_to = Some(place);
        self.switch_select = None;
        self.begin_quit();
    }
}

/// relations.map-column-types: 箱の列の印の字(列の見出しと同じ型の印と、リンクの列の印)。
fn mark_text(app: &App, m: Mark) -> &'static str {
    use mdgrid::types::Kind;
    let kind = match m {
        Mark::Link => return super::glyphs::glyph(app, super::glyphs::Glyph::Link),
        Mark::Number => Kind::Number,
        Mark::Date => Kind::Date,
        Mark::DateTime => Kind::DateTime,
        Mark::Check => Kind::Checkbox,
        Mark::List => Kind::List,
        Mark::Select => Kind::Text,
    };
    super::view::kind_mark(app, kind, true).unwrap_or_default()
}

/// 窓: 枠と題の付いた w×h の行。`focused` なら枠はアクセントの色(モダン)か太字の題(ほか)。
pub(crate) fn panel(
    app: &App,
    title: &str,
    body: Vec<Line<'static>>,
    w: usize,
    h: usize,
    focused: bool,
) -> Vec<Line<'static>> {
    let f: Frame = popup::frame(app);
    let look = super::look::look(app);
    let edge = match &look {
        Some(l) if focused => l.border(),
        Some(l) => l.faint(),
        None => Style::default(),
    };
    let title_st = match &look {
        Some(l) if focused => l.key(),
        Some(_) => Style::default().add_modifier(Modifier::BOLD),
        None => Style::default().add_modifier(Modifier::BOLD),
    };
    if w < 4 || h < 2 {
        return vec![Line::from(" ".repeat(w)); h];
    }
    let inner = w - 2;
    let t = fit(
        &format!(" {} ", sanitize(title)),
        inner.saturating_sub(1).min(width(title) + 2),
        Align::Left,
    );
    let mut out = Vec::new();
    out.push(Line::from(vec![
        Span::styled(format!("{}{}", f.tl, f.h), edge),
        Span::styled(t.clone(), title_st),
        Span::styled(
            format!("{}{}", f.line(inner.saturating_sub(1 + width(&t))), f.tr),
            edge,
        ),
    ]));
    let mut body = body.into_iter();
    for _ in 0..h.saturating_sub(2) {
        let mut spans = vec![Span::styled(f.v.to_string(), edge)];
        match body.next() {
            Some(line) => {
                let used: usize = line.spans.iter().map(|s| width(&s.content)).sum();
                spans.extend(line.spans);
                if used < inner {
                    spans.push(Span::raw(" ".repeat(inner - used)));
                }
            }
            None => spans.push(Span::raw(" ".repeat(inner))),
        }
        spans.push(Span::styled(f.v.to_string(), edge));
        out.push(Line::from(spans));
    }
    out.push(Line::from(Span::styled(f.bottom(inner), edge)));
    out
}

/// 盤のセルの見た目。
fn cell_style(c: &Cell, rm: &RelMap, look: Option<&Look>) -> Style {
    let sel_table = c.table == Some(rm.sel);
    let sel_link = c.link.is_some() && c.link == rm.link;
    match look {
        Some(l) => match c.role {
            Role::Frame if sel_table => l.border(),
            Role::Frame => l.faint(),
            Role::Title if sel_table => l.key(),
            Role::Title => Style::default().add_modifier(Modifier::BOLD),
            Role::Link if sel_link => l.selected(),
            Role::Link => Style::default().fg(l.accent),
            Role::Line | Role::Arrow | Role::Label if sel_link => l.key(),
            Role::Line | Role::Arrow | Role::Label => l.faint(),
            _ => Style::default(),
        },
        None => match c.role {
            Role::Title if sel_table => {
                Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
            }
            Role::Title => Style::default().add_modifier(Modifier::BOLD),
            Role::Link if sel_link => {
                Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
            }
            Role::Line | Role::Arrow | Role::Label if sel_link => {
                Style::default().add_modifier(Modifier::BOLD)
            }
            _ => Style::default(),
        },
    }
}

/// マップの窓の中身: 選んだ表の箱が見えるようにずらした盤の一部。
fn map_body(app: &App, rm: &RelMap, w: usize, h: usize) -> Vec<Line<'static>> {
    let look = super::look::look(app);
    let m = &rm.map;
    let b = m.boxes.get(rm.sel).copied();
    let (ox, oy) = map_offset(rm, w, h);
    let mut out = Vec::new();
    for y in oy..(oy + h).min(m.h) {
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut used = 0usize;
        let mut x = ox;
        while x < m.w && used < w {
            let c = m.cells[y][x];
            if c.ch == '\u{0}' {
                // 窓の左の端が幅2の文字の右半分なら、空白で埋めて桁を保つ(クリックの判定と同じ桁。REL-12)。
                if x == ox {
                    spans.push(Span::raw(" "));
                    used += 1;
                }
                x += 1;
                continue;
            }
            let cw = width(&c.ch.to_string());
            if used + cw > w {
                break;
            }
            // classic と色なしでは、選んだ表の題の左に `>`(色に頼らない。SR-15)。
            let ch = if look.is_none()
                && c.table == Some(rm.sel)
                && c.role == Role::Title
                && b.is_some_and(|bb| x == bb.x + 1 && y == bb.y + 1)
            {
                '>'
            } else {
                c.ch
            };
            spans.push(Span::styled(
                ch.to_string(),
                cell_style(&c, rm, look.as_ref()),
            ));
            used += cw;
            x += 1;
        }
        if used < w {
            spans.push(Span::raw(" ".repeat(w - used)));
        }
        out.push(Line::from(spans));
    }
    out
}

/// 左の表の一覧の中身。
fn list_body(app: &App, rm: &RelMap, w: usize) -> Vec<Line<'static>> {
    let look = super::look::look(app);
    rm.infos
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let sel = i == rm.sel;
            let count = t.rows.to_string();
            let name_w = w.saturating_sub(width(&count) + 3);
            let text = format!(
                "{}{} {}",
                if sel { ">" } else { " " },
                fit(&sanitize(&t.name), name_w, Align::Left),
                count
            );
            let st = match (&look, sel) {
                (Some(l), true) => l.selected(),
                (None, true) => Style::default().add_modifier(Modifier::REVERSED),
                _ => Style::default(),
            };
            Line::from(Span::styled(fit(&text, w, Align::Left), st))
        })
        .collect()
}

/// 右の詳細の中身: 選んだつながり(無ければ選んだ表)。
fn detail_body(app: &App, rm: &RelMap, w: usize) -> Vec<Line<'static>> {
    let look = super::look::look(app);
    let key_st = look
        .as_ref()
        .map(super::look::Look::faint)
        .unwrap_or_default();
    let strong = match &look {
        Some(l) => l.key(),
        None => Style::default().add_modifier(Modifier::BOLD),
    };
    // 項目の名前の欄: いちばん長い名前と空き2桁(値の欄をなるべく広く)。
    let kw = [
        Msg::RelMapKind,
        Msg::RelMapColumn,
        Msg::RelMapTarget,
        Msg::RelMapLinks,
        Msg::RelMapReverse,
        Msg::RelMapRows,
    ]
    .iter()
    .map(|m| width(m.text()))
    .max()
    .unwrap_or(7)
        + 2;
    let row = |k: &str, v: String| -> Line<'static> {
        let kw = kw.min(w);
        Line::from(vec![
            Span::styled(fit(k, kw, Align::Left), key_st),
            Span::raw(fit(&sanitize(&v), w.saturating_sub(kw), Align::Left)),
        ])
    };
    let mut out = Vec::new();
    if let Some((k, l)) = rm.link.map(|k| (k, &rm.links[k])) {
        // base-view.display-name-everywhere: 列はその列のある表(元の表)の displayName。
        let column = rm.title_of(&l.from, &l.column);
        out.push(Line::from(Span::styled(
            fit(
                &sanitize(&format!("{}.{column} → {}", l.from, l.to)),
                w,
                Align::Left,
            ),
            strong,
        )));
        out.push(Line::from(" ".repeat(w)));
        out.push(row(
            Msg::RelMapKind.text(),
            if l.many {
                Msg::RelMapManyToMany.text().to_string()
            } else {
                Msg::RelMapManyToOne.text().to_string()
            },
        ));
        out.push(row(Msg::RelMapColumn.text(), column));
        out.push(row(Msg::RelMapTarget.text(), l.to.clone()));
        out.push(row(Msg::RelMapLinks.text(), l.pairs.len().to_string()));
        // relations.map-reverse: 逆向きは、行き先から元へ戻るつながりのうち、指し返す組のあるもの(選んだつながり
        // そのものは数えない)。列はその列のある表の displayName。
        let back: Vec<String> = relmap::reverse_of(&rm.links, k)
            .into_iter()
            .map(|x| rm.title_of(&rm.links[x].from, &rm.links[x].column))
            .collect();
        if !back.is_empty() {
            out.push(row(Msg::RelMapReverse.text(), back.join(", ")));
        }
        out.push(Line::from(" ".repeat(w)));
        out.push(Line::from(Span::styled(
            fit(Msg::RelMapTop.text(), w, Align::Left),
            strong,
        )));
        // screen.note-name-everywhere: 行き先の名前にも、ノートの欄と同じ名前の正規表現を当てる(数えるのは元の名前ごと)。
        for (name, k) in relmap::top_targets(l, 5) {
            let count = k.to_string();
            let nw = w.saturating_sub(width(&count) + 2);
            let name = sanitize(&super::view::note_name_of(app, &name));
            out.push(Line::from(format!(
                " {} {count}",
                fit(&name, nw, Align::Left)
            )));
        }
    } else {
        let t = &rm.infos[rm.sel];
        out.push(Line::from(Span::styled(
            fit(&sanitize(&t.name), w, Align::Left),
            strong,
        )));
        out.push(row(Msg::RelMapRows.text(), t.rows.to_string()));
        out.push(Line::from(fit(Msg::RelMapNoLinks.text(), w, Align::Left)));
        for c in t.columns.iter().take(12) {
            out.push(Line::from(fit(
                &format!(" {}", sanitize(&rm.title(rm.sel, c))),
                w,
                Align::Left,
            )));
        }
    }
    out
}

/// 下のつながった行の中身: 選んだつながりのリンクの組。名前は、ノートの欄と同じ名前の正規表現を当てたもの
/// (screen.note-name-everywhere)。
fn linked_body(app: &App, rm: &RelMap, w: usize, vis: usize) -> Vec<Line<'static>> {
    let Some(l) = rm.link.map(|k| &rm.links[k]) else {
        return Vec::new();
    };
    let name =
        |p: &std::path::Path| sanitize(&super::view::note_name_of(app, &relations::file_stem(p)));
    let look = super::look::look(app);
    l.pairs
        .iter()
        .enumerate()
        .skip(linked_top(rm, vis))
        .map(|(i, (a, b))| {
            // keyboard.mouse-has-key: Tab で欄へ移って選んでいる行には `>`(表の選んだ行と同じ見せ方)。
            let sel = rm.row == Some(i);
            let text = fit(
                &format!(
                    "{}{}  {}  {}",
                    if sel { ">" } else { " " },
                    name(a),
                    "→",
                    name(b)
                ),
                w,
                Align::Left,
            );
            let st = match (&look, sel) {
                (Some(lk), true) => lk.selected(),
                (None, true) => Style::default().add_modifier(Modifier::REVERSED),
                _ => Style::default(),
            };
            Line::from(Span::styled(text, st))
        })
        .collect()
}

/// 下のつながった行の欄で、見せる一番上の行(選んでいる行が `vis` 行の中に見えるように)。
fn linked_top(rm: &RelMap, vis: usize) -> usize {
    rm.row.map_or(0, |r| (r + 1).saturating_sub(vis.max(1)))
}

/// 1つの段組み(狭い画面): 表とつながりの一覧の文字。
fn one_body(app: &App, rm: &RelMap, w: usize) -> Vec<Line<'static>> {
    let mut out = list_body(app, rm, w);
    out.push(Line::from(" ".repeat(w)));
    let look = super::look::look(app);
    for (k, l) in rm.links.iter().enumerate() {
        let sel = rm.link == Some(k);
        let column = rm.title_of(&l.from, &l.column);
        let text = format!(
            "{}{}",
            if sel { ">" } else { " " },
            relmap::link_text_as(l, &column)
        );
        let st = match (&look, sel) {
            (Some(lk), true) => lk.selected(),
            (None, true) => Style::default().add_modifier(Modifier::REVERSED),
            _ => Style::default(),
        };
        out.push(Line::from(Span::styled(
            fit(&sanitize(&text), w, Align::Left),
            st,
        )));
    }
    out
}

/// 横に並べる(各窓は同じ高さの行の並び)。
pub(crate) fn side_by_side(cols: Vec<Vec<Line<'static>>>) -> Vec<Line<'static>> {
    let h = cols.iter().map(Vec::len).max().unwrap_or(0);
    (0..h)
        .map(|y| {
            let mut spans = Vec::new();
            for c in &cols {
                if let Some(l) = c.get(y) {
                    spans.extend(l.spans.clone());
                }
            }
            Line::from(spans)
        })
        .collect()
}

/// 関係マップの画面の全部(上の端・窓・下の帯・メッセージ行)。
pub(crate) fn render(app: &App, w: usize, h: usize) -> Vec<Line<'static>> {
    let Some(rm) = app.relmap.as_ref() else {
        return vec![Line::from(" ".repeat(w)); h];
    };
    // SR-1: ヘッダーの上の余白(表の画面と同じ行にヘッダーを出す)。
    let mut lines = super::bands::top_lines(app, w);
    lines.push(super::bands::header(app, w));
    // CE-25: ヘッダーの下に、表の画面の帯の上の余白と同じ行の数を空ける(「+ 新規」を帯の真ん中の行と同じ行に
    // 置くため)。
    for _ in 0..super::bands::bar_padding(app) {
        lines.push(Line::from(" ".repeat(w)));
    }
    let off = lines.len() - 1;
    let h = h.saturating_sub(off);
    let g = geo(w, h);
    let (top_h, linked_h) = (g.top_h, g.linked_h);
    let title_map = Msg::RelMapTitle.text();
    let (_, mw) = g.map;
    let map_panel = |body: Vec<Line<'static>>| panel(app, title_map, body, mw, top_h, true);
    let detail_panel = |dw: usize| {
        panel(
            app,
            Msg::RelMapDetail.text(),
            detail_body(app, rm, dw.saturating_sub(2)),
            dw,
            top_h,
            false,
        )
    };
    let mut body = match (g.panes, g.list, g.detail) {
        (Panes::One, _, _) => {
            let skip = one_scroll(rm, top_h.saturating_sub(2));
            map_panel(
                one_body(app, rm, mw.saturating_sub(2))
                    .into_iter()
                    .skip(skip)
                    .collect(),
            )
        }
        (_, list, Some((_, dw))) => {
            let mut cols = Vec::new();
            if let Some((_, lw)) = list {
                cols.push(panel(
                    app,
                    Msg::RelMapTables.text(),
                    list_body(app, rm, lw.saturating_sub(2)),
                    lw,
                    top_h,
                    false,
                ));
            }
            cols.push(map_panel(map_body(
                app,
                rm,
                mw.saturating_sub(2),
                top_h.saturating_sub(2),
            )));
            cols.push(detail_panel(dw));
            side_by_side(cols)
        }
        // 2つ・3つの段組みには必ず詳細がある。
        (_, _, None) => map_panel(map_body(
            app,
            rm,
            mw.saturating_sub(2),
            top_h.saturating_sub(2),
        )),
    };
    if linked_h > 0 {
        body.extend(panel(
            app,
            Msg::RelMapLinked.text(),
            linked_body(app, rm, w.saturating_sub(2), linked_h.saturating_sub(2)),
            w,
            linked_h,
            rm.row.is_some(),
        ));
    }
    lines.extend(body);
    while lines.len() < off + h.saturating_sub(2) {
        lines.push(Line::from(" ".repeat(w)));
    }
    lines.truncate(off + h.saturating_sub(2));
    // CE-25: 「+ 新規」は表の画面のビューの帯の真ん中の行と同じ行・同じ桁(窓の上の縁の右の端)。
    if let Some(l) = lines.get_mut(off + 1) {
        *l = super::bands::relmap_new_overlay(app, l, w);
    }
    // REL-8: 画面の型のメニューの窓(関係マップから開いたとき)。
    super::screen_menu::overlay(app, &mut lines, w);
    // workspace.switch-open: お気に入りのワークスペースの切り替えの一覧。
    super::switch::overlay(app, &mut lines, w);
    super::key_notice::overlay(app, &mut lines, w);
    // パレット(関係マップから開いたとき)。
    if app.mode == Mode::Palette {
        super::help::palette_overlay(app, &mut lines, w);
    }
    lines.push(super::bands::footer(app, w));
    lines.push(super::bands::message(app, w));
    lines
}
