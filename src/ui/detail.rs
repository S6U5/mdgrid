//! 詳細の表示(`impl App` の続き。NV-6・SR-16): `K` で選んだ行の全プロパティを縦に並べ、長い値は折り返して
//! 全文を見せる。Enter で選んだプロパティの編集(入力ボックスはその値の欄に出す)、Esc と `K` で閉じる。
//! プロパティの下に、本文(フロントマターのあと)の先頭の最大 20 行を読むだけで見せる(折り返さず幅で切る。選べない)。

use super::app::App;
use super::cell::shown;
use super::input::new_value_text;
use super::keymap::{Action, Mode};
use super::view::{footer, message};
use super::width::{fit, sanitize, take, width, wrap, Align};
use mdgrid::base::Shown;
use mdgrid::i18n::Msg;
use mdgrid::source::{NewValue, RowId, Value};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

/// 詳細の表示の状態。
pub(crate) struct Detail {
    pub row: RowId,
    /// 選んだプロパティの添字。
    pub sel: usize,
    /// 見えている先頭の行(本文の行)。
    pub top: usize,
}

/// 本文の1行: どのプロパティか、そのプロパティの最初の行か、見せる文字(印・キーの欄・値の欄)。
/// ノートの本文の節の行は prop が `NOT_PROP`(選べない)。
struct BodyLine {
    prop: usize,
    first: bool,
    /// ノートの本文の節の見出し(太字)。
    head: bool,
    text: String,
}

/// ノートの本文の節の行の prop(どのプロパティでもない)。
const NOT_PROP: usize = usize::MAX;

/// ノートの本文の節に見せる行の数の上限(NV-6)。超えたら「…」の行を足す。
const NOTE_BODY_MAX: usize = 20;

/// ノートの本文の節の行(見せる文字。制御文字は置き換える)。先頭と末尾の空行は除く。本文が無ければ空。
fn note_body_lines(body: &str) -> Vec<String> {
    let lines: Vec<&str> = body.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let blank = |l: &&str| l.trim().is_empty();
    let Some(start) = lines.iter().position(|l| !blank(l)) else {
        return Vec::new();
    };
    let end = lines
        .iter()
        .rposition(|l| !blank(l))
        .map_or(start, |e| e + 1);
    let lines = &lines[start..end];
    let mut out: Vec<String> = lines
        .iter()
        .take(NOTE_BODY_MAX)
        .map(|l| sanitize(l))
        .collect();
    if lines.len() > NOTE_BODY_MAX {
        out.push("…".into());
    }
    out
}

impl App {
    /// `K`: 選んだ行の詳細の表示を開く。
    pub(crate) fn open_detail(&mut self) {
        let Some(row) = self.cur_row() else {
            self.message = Some(Msg::DetailNoRow.text().into());
            return;
        };
        let props = self.detail_props(&row);
        let sel = self
            .cols
            .get(self.col)
            .and_then(|c| props.iter().position(|p| p == c))
            .unwrap_or(0);
        self.detail = Some(Detail { row, sel, top: 0 });
        self.set_mode(Mode::Detail);
        self.detail_scroll();
    }

    /// 詳細に出すプロパティ: 表の列(隠した列も)のあとに、表に無いこのノートのキー。
    pub(crate) fn detail_props(&self, row: &RowId) -> Vec<String> {
        let mut out: Vec<String> = self.cols.clone();
        for (c, _, _) in &self.hidden {
            if !out.contains(c) {
                out.push(c.clone());
            }
        }
        // navigation.detail-declared-columns: 表を作った人が置いた列は、値が無くても空欄で並べる(詳細から埋める)。
        if let Some(b) = &self.base {
            for c in b.base.declared_columns() {
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
        for c in self.src.columns() {
            if !out.contains(&c) && self.src.get(row, &c).value.is_some() {
                out.push(c);
            }
        }
        out
    }

    /// 詳細に出す値の全文(改行も保つ)。ためた値は `*`、読むだけは `#` を先頭に。名前のある値
    /// (`[rules.<列>] labels`・`icons`)は表のセルと同じ名前で見せる(navigation.value-labels-cells)。
    pub(crate) fn detail_text(&self, row: &RowId, col: &str) -> String {
        let label = |v: &str| super::cell::label_of(self, col, v);
        if let Some(nv) = self.changes.pending(row, col) {
            let named = match nv {
                NewValue::Str(v) => label(v),
                _ => None,
            };
            return format!("*{}", named.unwrap_or_else(|| new_value_text(nv)));
        }
        let s = shown(self, row, col);
        if let Shown::Prop(c) = self.cell(row, col) {
            if let Some(Value::Str(v)) = &c.value {
                if !v.is_empty() {
                    // navigation.detail-same-text: 全文(改行も保つ)を、表のセルと同じ名前・日付と日時の見せ方・
                    // リンクの行き先の名前で。
                    let mark = if s.locked.is_some() { "#" } else { "" };
                    let text = label(v)
                        .or_else(|| super::cell::date_text(self, col, v))
                        .or_else(|| self.link_text(row, &Value::Str(v.clone())))
                        .unwrap_or_else(|| v.clone());
                    return format!("{mark}{text}");
                }
            }
        }
        // SR-35: 部品(☑・札)は表の中だけ。詳細は値の文字で見せる(名前のある値は名前、リンクは行き先の名前)。
        if let Shown::Prop(c) = self.cell(row, col) {
            let rich =
                s.part != super::cell::CellPart::None || matches!(c.value, Some(Value::Bool(_)));
            if let (true, Some(v)) = (rich && s.locked.is_none(), &c.value) {
                return match v {
                    Value::Bool(_) => super::cell::value_plain(v),
                    _ => self
                        .link_text(row, v)
                        .unwrap_or_else(|| super::cell::labeled_text(self, col, v)),
                };
            }
        }
        s.text
    }

    /// キーの欄の幅(長いキーは切る)。
    fn detail_key_w(&self, props: &[String], w: usize) -> usize {
        props
            .iter()
            .map(|p| width(&sanitize(&self.title(p))))
            .max()
            .unwrap_or(1)
            .clamp(4, (w / 3).max(4))
    }

    /// 本文の行(プロパティごとに、キーと折り返した値)。
    fn detail_body(&self, d: &Detail, w: usize) -> Vec<BodyLine> {
        let props = self.detail_props(&d.row);
        let kw = self.detail_key_w(&props, w);
        let vw = w.saturating_sub(kw + 3).max(1);
        let mut out = Vec::new();
        for (i, p) in props.iter().enumerate() {
            let editing = self.mode == Mode::Edit && i == d.sel;
            let vals = if editing {
                vec![String::new()]
            } else {
                wrap(&self.detail_text(&d.row, p), vw)
            };
            for (k, v) in vals.into_iter().enumerate() {
                let key = if k == 0 {
                    fit(&sanitize(&self.title(p)), kw, Align::Left)
                } else {
                    " ".repeat(kw)
                };
                let mark = if k == 0 && i == d.sel { ">" } else { " " };
                out.push(BodyLine {
                    prop: i,
                    first: k == 0,
                    head: false,
                    text: format!("{mark}{key}  {v}"),
                });
            }
        }
        let note = note_body_lines(&self.src.body(&d.row).unwrap_or_default());
        if !note.is_empty() {
            let line = |head: bool, text: String| BodyLine {
                prop: NOT_PROP,
                first: false,
                head,
                text,
            };
            out.push(line(false, String::new()));
            out.push(line(true, format!(" {}", Msg::DetailBody.text())));
            out.extend(note.into_iter().map(|t| line(false, format!(" {t}"))));
        }
        out
    }

    /// 本文の高さ(見出し・下の帯・メッセージ行を除く)。
    fn detail_height(&self) -> usize {
        (self.size.1.saturating_sub(1) as usize)
            .saturating_sub(3)
            .max(1)
    }

    /// 選んだプロパティの最初の行が見えるように流す。
    fn detail_scroll(&mut self) {
        let w = self.size.0.saturating_sub(1) as usize;
        let h = self.detail_height();
        let Some(d) = &self.detail else {
            return;
        };
        let body = self.detail_body(d, w);
        let first = body
            .iter()
            .position(|l| l.prop == d.sel && l.first)
            .unwrap_or(0);
        let last = body.iter().rposition(|l| l.prop == d.sel).unwrap_or(first);
        let mut top = d.top;
        if first < top {
            top = first;
        } else if last >= top + h {
            top = (last + 1 - h).min(first);
        }
        if let Some(d) = &mut self.detail {
            d.top = top;
        }
    }

    /// navigation.detail-next-note: 詳細の表示のまま、表の次(`next`)か前のノートの行へ移る。見出しの行と空きは
    /// 飛ばす。選んでいた項目(同じ名前の列)はそのまま。端では動かず、そのことを言う。
    fn detail_step(&mut self, next: bool) {
        let Some(d) = &self.detail else {
            return;
        };
        let (row, sel) = (d.row.clone(), d.sel);
        let prop = self.detail_props(&row).get(sel).cloned();
        let at = (0..self.slots.len())
            .find(|&i| self.slot_key(i) == Some(super::grid::SlotKey::Row(row.clone())))
            .unwrap_or(self.row);
        let is_row = |i: &usize| matches!(self.slots.get(*i), Some(super::grid::Slot::Row(_)));
        let to = if next {
            (at + 1..self.slots.len()).find(is_row)
        } else {
            (0..at).rev().find(is_row)
        };
        let Some(to) = to else {
            self.message = Some(Msg::DetailNoMore.into());
            return;
        };
        self.row = to;
        self.message = None;
        self.scroll_into_view();
        let Some(row) = self.cur_row() else {
            return;
        };
        let props = self.detail_props(&row);
        let sel = prop
            .and_then(|p| props.iter().position(|x| *x == p))
            .unwrap_or(0);
        self.detail = Some(Detail { row, sel, top: 0 });
        self.detail_scroll();
    }

    /// 詳細の表示の動作(SR-16)。
    pub(crate) fn detail_action(&mut self, action: Action) {
        let Some(d) = &self.detail else {
            return self.set_mode(Mode::Table);
        };
        let n = self.detail_props(&d.row).len();
        let page = self.detail_height();
        let Some(d) = &mut self.detail else {
            return;
        };
        match action {
            Action::Close => {
                self.detail = None;
                self.set_mode(Mode::Table);
                return;
            }
            Action::Down
            | Action::Up
            | Action::PageDown
            | Action::PageUp
            | Action::Top
            | Action::Bottom => {
                d.sel = super::popup::step_sel(d.sel, n, action, page).unwrap_or(d.sel);
            }
            Action::Edit if self.readonly => {
                self.message = Some(super::startup::READONLY.into());
            }
            Action::Edit => {
                let (row, sel) = (d.row.clone(), d.sel);
                if let Some(col) = self.detail_props(&row).get(sel).cloned() {
                    self.open_edit_at(row, col);
                }
            }
            Action::NextNote | Action::PrevNote => {
                return self.detail_step(action == Action::NextNote);
            }
            Action::Help => self.open_help(),
            // navigation.detail-url-open: 選んでいる項目の値が URL ならその URL、無ければ行の URL(表の `O` と同じ道)。
            Action::OpenUrl => {
                let (row, sel) = (d.row.clone(), d.sel);
                match self
                    .detail_props(&row)
                    .get(sel)
                    .and_then(|p| self.value_url(&row, p))
                {
                    Some(url) => self.open_url(&url),
                    None => self.open_row_url(&row),
                }
            }
            _ => {}
        }
        self.detail_scroll();
    }

    /// navigation.detail-click-select・navigation.detail-url-open: 項目の行(折り返した行も)のクリックでその項目を
    /// 選び、選んでいる項目の値の全体が URL なら、値の欄のもう一度のクリックで開く(表の `O` と同じ道)。
    /// tbd~navigation.detail-reclick: URL でない項目のもう一度のクリックは、選んだままにする。
    pub(crate) fn detail_click(&mut self, x: u16, y: u16) {
        let w = self.size.0.saturating_sub(1) as usize;
        let (x, y) = (x as usize, y as usize);
        // 1行目は見出し。本文はその下から `detail_height` 行。
        if y == 0 || y > self.detail_height() {
            return;
        }
        let Some(d) = &self.detail else {
            return;
        };
        let (row, sel) = (d.row.clone(), d.sel);
        let Some(prop) = self
            .detail_body(d, w)
            .get(d.top + y - 1)
            .map(|l| l.prop)
            .filter(|&p| p != NOT_PROP)
        else {
            return;
        };
        let props = self.detail_props(&row);
        let on_value = x > self.detail_key_w(&props, w) + 2;
        let url = props.get(prop).and_then(|p| self.value_url(&row, p));
        if let Some(d) = &mut self.detail {
            d.sel = prop;
        }
        self.message = None;
        self.detail_scroll();
        if let (true, true, Some(url)) = (prop == sel, on_value, url) {
            self.open_url(&url);
        }
    }

    /// 詳細の表示から開いた入力の Tab / Shift+Tab: 確定して、下・上のプロパティを選ぶ。扱ったら true。
    pub(crate) fn detail_input_action(&mut self, action: Action) -> bool {
        if self.detail.is_none() || !matches!(action, Action::CommitNext | Action::CommitPrev) {
            return false;
        }
        self.input_action(Action::Commit);
        if self.mode == Mode::Detail {
            let a = if action == Action::CommitNext {
                Action::Down
            } else {
                Action::Up
            };
            self.detail_action(a);
        }
        true
    }
}

/// 入力ボックスの位置(詳細の表示から編集しているとき): 桁・行・幅。
pub(crate) fn detail_input_at(app: &App, w: usize) -> Option<(usize, usize, usize)> {
    if app.mode != Mode::Edit {
        return None;
    }
    detail_anchor(app, w)
}

/// 選んだプロパティの値の欄の位置(桁・行・幅)。見えていなければ None(リストの選択の窓の置き場。CE-16)。
pub(crate) fn detail_anchor(app: &App, w: usize) -> Option<(usize, usize, usize)> {
    let d = app.detail.as_ref()?;
    let body = app.detail_body(d, w);
    let i = body.iter().position(|l| l.prop == d.sel && l.first)?;
    if i < d.top || i >= d.top + app.detail_height() {
        return None;
    }
    let props = app.detail_props(&d.row);
    let x = 1 + app.detail_key_w(&props, w) + 2;
    Some((x, 1 + i - d.top, w.saturating_sub(x).max(1)))
}

/// 入力の見せる文字とカーソルの桁(カーソルが見えるように左を落とす)。新しいノートの欄(new_note.rs)も使う。
pub(crate) fn input_view(app: &App, room: usize) -> Option<(String, usize)> {
    let input = app.input.as_ref()?;
    let mut before = sanitize(&input.text[..input.cursor]);
    while width(&before) + 1 > room && !before.is_empty() {
        let first = before.graphemes(true).next().map_or(0, str::len);
        before.drain(..first);
    }
    let after = sanitize(&input.text[input.cursor..]);
    let cx = width(&before).min(room.saturating_sub(1));
    Some((take(&format!("{before}{after}"), room), cx))
}

/// (x, y) が詳細の表示の入力ボックスの中か(クリックで確定しない。CE-1)。
pub(crate) fn in_detail_input(app: &App, x: u16, y: u16) -> bool {
    let w = app.size.0.saturating_sub(1) as usize;
    detail_input_at(app, w).is_some_and(|(ix, iy, room)| {
        y as usize == iy && (x as usize) >= ix && (x as usize) < ix + room
    })
}

/// 端末のカーソルの位置(詳細の表示から編集しているとき。SR-17)。
pub(crate) fn detail_cursor(app: &App) -> Option<(u16, u16)> {
    let w = app.size.0.saturating_sub(1) as usize;
    let (x, y, room) = detail_input_at(app, w)?;
    let (_, cx) = input_view(app, room)?;
    Some(((x + cx) as u16, y as u16))
}

/// 詳細の表示の画面: 見出し・本文・下の帯・メッセージ行。
pub(crate) fn render_detail(app: &App, w: usize, h: usize) -> Vec<Line<'static>> {
    let Some(d) = &app.detail else {
        return Vec::new();
    };
    let body = app.detail_body(d, w);
    let props = app.detail_props(&d.row);
    let body_h = h.saturating_sub(3);
    let bold = Style::default().add_modifier(Modifier::BOLD);
    let head = Msg::DetailHead.fill(&[
        &sanitize(&app.src.label(&d.row)),
        &(d.sel + 1).min(props.len()),
        &props.len(),
    ]);
    let mut lines = vec![Line::from(Span::styled(fit(&head, w, Align::Left), bold))];
    let input = detail_input_at(app, w);
    let key_w = (!props.is_empty()).then(|| app.detail_key_w(&props, w));
    for (k, l) in body.iter().enumerate().skip(d.top).take(body_h) {
        let y = 1 + k - d.top;
        if let Some((x, _, room)) = input.filter(|(_, iy, _)| *iy == y) {
            // 狭い端末では値の欄が幅の外に出る。行は幅で切る(SR-9)。
            let x = x.min(w);
            let room = room.min(w - x);
            let (t, _) = input_view(app, room).unwrap_or_default();
            let st = Style::default().add_modifier(Modifier::UNDERLINED | Modifier::BOLD);
            lines.push(Line::from(vec![
                Span::raw(fit(&l.text, x, Align::Left)),
                Span::styled(fit(&t, room, Align::Left), st),
            ]));
            continue;
        }
        // SR-33: モダンな見た目では、選んでいる項目の行は背景の色(表と同じ)、見出し(本文)はアクセントの色。
        let st = match (super::look::look(app), l.head, l.prop == d.sel) {
            (Some(lk), true, _) => lk.key(),
            (Some(lk), false, true) => lk.selected(),
            (None, true, _) | (None, _, true) => bold,
            _ => Style::default(),
        };
        // cell-view.url-full-target: 折り返した URL のどの行にも、全体の URL を行き先に付ける。
        if let (Some(p), Some(kw)) = (props.get(l.prop), key_w) {
            let x = (kw + 3).min(w);
            let head = take(&l.text, x);
            let val = &l.text[head.len()..];
            if width(&head) == x && x + width(val) <= w {
                if let Some(url) = app.link_url(&app.plain(&d.row, p)) {
                    app.url_spots.push(x, lines.len(), val.to_string(), &url);
                }
            }
        }
        lines.push(Line::from(Span::styled(fit(&l.text, w, Align::Left), st)));
    }
    while lines.len() < h.saturating_sub(2) {
        lines.push(Line::from(" ".repeat(w)));
    }
    lines.truncate(h.saturating_sub(2));
    super::date_words::overlay(app, &mut lines, w);
    super::list::overlay(app, &mut lines, w);
    super::listpick::overlay(app, &mut lines, w);
    lines.push(footer(app, w));
    lines.push(message(app, w));
    lines.truncate(h);
    lines
}
