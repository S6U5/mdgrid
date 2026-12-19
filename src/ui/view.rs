//! 描画の純関数: `(幅, 高さ, &App) → 行の列`。状態は書き換えない。
//! 画面は上から、ヘッダー・ビューのタブ・検索の欄(NV-23)・設定の帯(NV-16)・表(列の見出しと行)・
//! 下の帯・メッセージ行(SR-1)。
//! 編集のモードでは選んだセルの位置に入力ボックス(CE-1)、保存の確認のモードでは差分の画面(WB-9・WB-16)、
//! 終了の確認のモードでは表の上に確認の帯(WB-11)を出す。
//! セルの文字は width.rs で切り詰めてから ratatui に渡す(SR-9)。ヘッダー・タブ・下の帯・メッセージ行は bands.rs、
//! 詳細の表示(NV-6)は detail.rs。

use super::app::{App, ColorMode};
pub(crate) use super::bands::{
    band, bar_at, bar_rows, chip_at, chip_rows, chips, footer, header, message, prompt_cursor,
    quit_overlay, tab_at, tab_rows, view_bar_lines,
};
use super::cell::{align_of, cell_lines, shown, val_text, CellPart};
use super::display::{col_sep, num_span, num_width, zebra};
use super::grid::{Drag, Slot};
use super::input::input_box;
pub use super::input::{cursor, in_input};
use super::keymap::Mode;
use super::review::render_review;
use super::width::{fit, sanitize, set_ambiguous_wide, take, width, Align};
use mdgrid::display::NotePath;
use mdgrid::expr::Val;
use mdgrid::i18n::Msg;
use mdgrid::source::RowId;
use mdgrid::summary::Summary;
use mdgrid::types::Kind;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

/// 表の上下にある帯の数(ヘッダー・列の見出し・下の帯・メッセージ行。タブは `tab_rows`)。
const CHROME: usize = 4;
/// 表の最初の行の画面の行(ヘッダー・列の見出しの下。タブ・検索の欄・設定の帯を除いて)。
const DATA_Y: usize = 2;
/// ノートの列の見出し(今の言語は `LABEL_HEADER.text()`)。
pub(crate) const LABEL_HEADER: Msg = Msg::NoteColumn;

/// 表の最初の行の画面の行。タブ(SR-20)・検索の欄(NV-23)・設定の帯(NV-16)が出ていれば、その分だけ下がる。
pub(crate) fn data_y(app: &App) -> usize {
    super::bands::top_rows(app) + DATA_Y + tab_rows(app) + bar_rows(app) + chip_rows(app)
}

/// 高さ `area_h` の画面の、表の中の行の数。集計の行(BV-14)があれば1行減る。
pub(crate) fn table_height(app: &App, area_h: usize) -> usize {
    area_h.saturating_sub(
        super::bands::top_rows(app)
            + chrome(app)
            + tab_rows(app)
            + bar_rows(app)
            + chip_rows(app)
            + summary_rows(app),
    )
}

/// 表の上下にある帯の数。縦に並べた表の区画(stack.*)では、見出しの1行と列の見出しだけ(下の帯とメッセージ行は
/// 画面に1つずつ)。
fn chrome(app: &App) -> usize {
    if super::stack::in_region(app) {
        CHROME - TAIL
    } else {
        CHROME
    }
}

/// 下の帯とメッセージ行の数。
const TAIL: usize = 2;

/// 集計の行の数(BV-14)。集計の無いビューでは 0。
pub(crate) fn summary_rows(app: &App) -> usize {
    usize::from(!app.built.summaries.is_empty())
}

/// 列の集計の文字「集計の名前 値」(BV-14)。日付はセルと同じ形(CE-22)。値が空なら名前だけ。
fn summary_text(app: &App, col: &str) -> Option<String> {
    let (_, s, v) = app.built.summaries.iter().find(|(c, _, _)| c == col)?;
    Some(summary_cell(app, col, *s, v))
}

/// 集計1つの「集計の名前 値」。名前は `summary_labels` で書き換えた名前が先(base-view.summary-labels)。
/// 数の値には列の数の見せ方を当てる(件数を数える集計は除く。cell-view.number-format-totals)。
fn summary_cell(app: &App, col: &str, s: Summary, v: &Val) -> String {
    let value = match v {
        Val::Date(d) => app.date_format.format(*d),
        Val::Num(_) if !s.counts() => {
            super::cell::number_val_text(app, col, v).unwrap_or_else(|| val_text(v))
        }
        other => val_text(other),
    };
    let label = app
        .built
        .summary_labels
        .get(col)
        .map_or_else(|| s.label().to_string(), |l| sanitize(l));
    if value.is_empty() {
        label
    } else {
        format!("{label} {}", sanitize(&value))
    }
}

/// まとまり `g` の列 `col` の小計の文字(base-view.summaries-per-group)。集計の無い列は None。
fn group_summary_text(app: &App, g: usize, col: &str) -> Option<String> {
    let (_, s, v) = app
        .built
        .group_summaries
        .get(g)?
        .iter()
        .find(|(c, _, _)| c == col)?;
    Some(summary_cell(app, col, *s, v))
}

/// 表の下の集計の行(BV-14): ノートの列に「集計」、集計した列の下に「名前 値」。列の位置と横の送りは表と同じ。
fn summary_row(app: &App, lay: &Layout, cols: &[(usize, usize)]) -> Line<'static> {
    let bold = Style::default().add_modifier(Modifier::BOLD);
    let sep = col_sep(app);
    let mut spans = vec![
        Span::raw(" ".repeat(lay.label_x())),
        Span::styled(fit(Msg::SummaryRow.text(), lay.label_w, Align::Left), bold),
    ];
    for &(j, cw) in cols {
        spans.push(Span::raw(sep));
        let text = summary_text(app, &app.cols[j]).unwrap_or_default();
        let align = match app.kinds[j] {
            Kind::Number => Align::Right,
            _ => Align::Left,
        };
        spans.push(Span::raw(fit(&text, cw, align)));
    }
    pad(spans, lay.width, Style::default())
}

/// 列の幅の決め方の結果。
pub(crate) struct Layout {
    /// 描ける幅(右端の1桁を除いた幅)。
    pub width: usize,
    /// 行番号の欄の幅(数の桁と後ろの空白1つ。出さなければ 0。SR-20)。
    pub num_w: usize,
    pub label_w: usize,
    pub widths: Vec<usize>,
    /// 左に固定した列の数(NV-4)。
    pub frozen: usize,
}

impl Layout {
    /// ノートの列が始まる位置(選択の印1桁 + 行番号の欄)。
    pub(crate) fn label_x(&self) -> usize {
        1 + self.num_w
    }

    /// 値の列が始まる位置(選択の印1桁 + 行番号の欄 + ノートの列 + 区切り1つ)。
    pub(crate) fn data_x(&self) -> usize {
        self.label_x() + self.label_w + 1
    }

    /// 固定した列と、`left` から `col` までの列が全部見えるか(SR-3・NV-4)。
    pub fn fits(&self, left: usize, col: usize) -> bool {
        let frozen = self.frozen.min(self.widths.len());
        if col < frozen {
            return true;
        }
        let fixed: usize = self.widths[..frozen].iter().map(|w| w + 1).sum();
        let from = left.max(frozen);
        if from > col {
            return true;
        }
        let used: usize = self.widths[from..=col].iter().map(|w| w + 1).sum::<usize>() - 1;
        self.data_x() + fixed + used <= self.width
    }
}

/// 1列の幅の上限: 画面の幅の3割(CV-5)。
fn cap(area_w: usize) -> usize {
    (area_w * 3 / 10).max(3)
}

/// 左のノートの欄に名前と見出しを出さないか(印だけにする)。SR-29: 表の列に file.name があるとき。
/// SC-17: 行がノートでない表(CSV など。行の名前は1列目の値なので重ねて出さない)。
pub(crate) fn label_hidden(app: &App) -> bool {
    !app.src.notes() || app.cols.iter().any(|c| c == "file.name") || note_path(app) == NotePath::Off
}

/// ノートの欄のフォルダの出し方(SR-46。ビューの上書きを重ねた値)。
fn note_path(app: &App) -> NotePath {
    app.settings.display.over(&app.display).note_path
}

/// ノートの列の幅(見えている行の名前と見出しから。上限は CV-5 と同じ)。
fn label_width(app: &App, visible: &[&RowId], max: usize) -> usize {
    let head = if label_hidden(app) {
        0
    } else {
        width(LABEL_HEADER.text())
    };
    visible
        .iter()
        .map(|r| width(&label(app, r)))
        // navigation.parent-child-away-mark: 行の上に添えた薄い親の行の名前も入れる。
        .chain(
            visible
                .iter()
                .filter_map(|r| app.tree_ghosts.get(*r))
                .flatten()
                .map(|g| width(&ghost_text(app, g))),
        )
        // navigation.parent-child-away-fold: 下の行を畳んだ薄い行(添えた先の行が見えていない)の名前も入れる。
        .chain(
            (app.top..app.top + app.data_height())
                .filter_map(|i| app.ghost_at(i))
                .map(|g| width(&ghost_text(app, g))),
        )
        .chain([head])
        // BV-14: 集計の行の見出し(集計の無いビューでは数えない。幅は変わらない)。
        .chain((summary_rows(app) > 0).then(|| width(Msg::SummaryRow.text())))
        .max()
        .unwrap_or(1)
        .min(max)
}

/// 手で決めたノートの欄の幅を覚える鍵(screen.note-column-drag-width)。ノートの欄は、表の列に file.name が
/// あるときは名前を出さない(`label_hidden`)ので、列の幅の鍵と重ならない。
pub(crate) const NOTE_WIDTH_KEY: &str = "file.name";

/// 手で決めるノートの欄の幅の上限(値の列に1桁を残す)。
pub(crate) fn max_note_width(app: &App) -> usize {
    let area_w = app.size.0.saturating_sub(1) as usize;
    area_w.saturating_sub(num_width(app) + 3).max(1)
}

/// 設定 `display.column_width` に書いた列の幅(cell-view.column-width-config)。
fn config_width(app: &App, col: &str) -> Option<usize> {
    app.settings
        .display
        .over(&app.display)
        .column_width?
        .get(col)
}

/// 手で決めたか、設定に書いたノートの欄の幅(screen.note-column-drag-width・cell-view.column-width-config)。
/// 手で決めた幅が先。決めていないか、名前を出さない表では None。
fn manual_label_width(app: &App) -> Option<usize> {
    if label_hidden(app) {
        return None;
    }
    let w = app
        .widths
        .get(NOTE_WIDTH_KEY)
        .copied()
        .or_else(|| config_width(app, NOTE_WIDTH_KEY))?;
    Some(w.clamp(1, max_note_width(app)))
}

/// 手で決める列の幅の上限(値の列に使える幅。SR-3・NV-4)。
pub(crate) fn max_column_width(app: &App) -> usize {
    set_ambiguous_wide(app.ambiguous_wide);
    let area_w = app.size.0.saturating_sub(1) as usize;
    let visible = visible_rows(app);
    let label_w =
        manual_label_width(app).unwrap_or_else(|| label_width(app, &visible, cap(area_w)));
    area_w.saturating_sub(num_width(app) + label_w + 2)
}

/// 見えている行の値の幅から列の幅を決める(CV-5)。手で決めた幅(SR-3・NV-4)があればそれ。
pub(crate) fn layout(app: &App) -> Layout {
    set_ambiguous_wide(app.ambiguous_wide);
    let area_w = app.size.0.saturating_sub(1) as usize;
    let max = cap(area_w);
    let visible = visible_rows(app);
    let manual = manual_label_width(app);
    let label_w = manual.unwrap_or_else(|| label_width(app, &visible, max));
    let num_w = num_width(app);
    let room = area_w.saturating_sub(num_w + label_w + 2).max(1);
    let widths = app
        .cols
        .iter()
        .map(|c| {
            // 手で決めた幅が先、次が設定の幅(cell-view.column-width-config)。
            if let Some(w) = app.widths.get(c).copied().or_else(|| config_width(app, c)) {
                return w.clamp(1, room);
            }
            visible
                .iter()
                .map(|r| {
                    let s = shown(app, r, c);
                    // routine.rule-type-table: 添える次の回の日の幅も入れる(` 12/14(月)`)。
                    let hint = match &s.part {
                        CellPart::Hint(h) => 1 + width(h),
                        _ => 0,
                    };
                    width(&s.text) + hint
                })
                .chain([width(&head_text(app, c))])
                .chain(summary_text(app, c).map(|t| width(&t)))
                // base-view.summaries-per-group: まとまりの見出しの小計も列に入れる。
                .chain(
                    (0..app.groups.len())
                        .filter_map(|g| group_summary_text(app, g, c).map(|t| width(&t))),
                )
                .max()
                .unwrap_or(1)
                .clamp(1, max)
        })
        .collect::<Vec<usize>>();
    // 手で決めた幅は、まとまりの見出しのためにも広げない(決めた幅のまま)。
    let label_w = match manual {
        Some(w) => w,
        None => heading_room(app, label_w, &widths, num_w, max),
    };
    let mut lay = Layout {
        width: area_w,
        num_w,
        label_w,
        widths,
        frozen: 0,
    };
    lay.frozen = effective_frozen(&lay, app.frozen, app.col);
    lay
}

/// 固定した列のうち、選んだ列と一緒に画面に収まる数(NV-4・SR-3)。収まらなければ固定を一時的に減らして、
/// 選んだ列をいつも見せる(見えないセルを選ばない)。
fn effective_frozen(lay: &Layout, want: usize, col: usize) -> usize {
    let n = lay.widths.len();
    let mut f = want.min(n);
    while f > 0 {
        let ok = if col < f {
            let used: usize = lay.widths[..=col].iter().map(|w| w + 1).sum::<usize>() - 1;
            lay.data_x() + used <= lay.width
        } else {
            let fixed: usize = lay.widths[..f].iter().map(|w| w + 1).sum();
            lay.data_x() + fixed + lay.widths.get(col).copied().unwrap_or(0) <= lay.width
        };
        if ok {
            break;
        }
        f -= 1;
    }
    f
}

/// 固定するなら、左から `col` までの列が画面に収まるか(NV-4 の `F`)。
pub(crate) fn freeze_fits(app: &App, col: usize) -> bool {
    let lay = layout(app);
    if col >= lay.widths.len() {
        return false;
    }
    let used: usize = lay.widths[..=col].iter().map(|w| w + 1).sum::<usize>() - 1;
    lay.data_x() + used <= lay.width
}

/// 選んだセルが表の画面に描かれているか(見えないセルを直さない守り。SR-3)。
pub(crate) fn selected_drawn(app: &App) -> bool {
    // CV-8: 伸ばした行は、その行の1行目が表の中にあれば描かれている。
    if super::rows::slot_y(app, app.row).is_none() {
        return false;
    }
    let (_, cols) = visible_layout(app);
    cols.iter().any(|&(j, _)| j == app.col)
}

/// 見えているノートの行(見出しの行は除く)。
fn visible_rows(app: &App) -> Vec<&RowId> {
    app.slots
        .iter()
        .skip(app.top)
        .take(app.data_height())
        .filter_map(|s| match s {
            Slot::Row(r) => app.rows.get(*r),
            Slot::Head(_) | Slot::Gap => None,
        })
        .collect()
}

/// 留めている行(NV-12)の印。
pub(crate) const HELD_MARK: char = '~';

/// 行のノートの名前(SR-29・SR-46・SR-47: `.md` を除き、フォルダは note_path に従い、名前の正規表現を当てる)。
/// 字下げ・印(`!` `~` ▾ ▸)と WBS の番号は付けない(カンバンの札など、名前だけを見せる所で使う)。
pub(crate) fn note_name(app: &App, row: &RowId) -> String {
    let full = app.src.label(row);
    let s = match note_path(app) {
        NotePath::Full => full.as_str(),
        NotePath::Name => full.rsplit('/').next().unwrap_or(&full),
        _ => full
            .strip_prefix(app.built.label_prefix.as_str())
            .unwrap_or(&full),
    };
    let s = s.strip_suffix(".md").unwrap_or(s);
    sanitize(&note_name_of(app, s))
}

/// SR-47・screen.note-name-everywhere: ノートの名前 `name`(`.md` を除いたもの)に、ノートの欄と同じ名前の正規表現
/// (`display.note_name`)を当てる。フォルダがあれば最後の名前の部分だけに当てる。関係マップ・横断の検索など、
/// 表の行でない名前を見せる所で使う。
pub(crate) fn note_name_of(app: &App, name: &str) -> String {
    match app.settings.display.over(&app.display).note_name {
        Some(re) => re.apply_last(name),
        None => name.to_string(),
    }
}

/// navigation.parent-child-away-mark: 別のまとまりにある親を添えた薄い行の、左の端の印(色に頼らない)。
pub(crate) const GHOST_MARK: &str = "^";

/// 行の表示名。外で変わった行・同期の競合ファイルには `!`、値を直して元の位置に留めている行には `~`
/// を付ける(色に頼らない)。
pub(crate) fn label(app: &App, row: &RowId) -> String {
    label_in(app, row, 0)
}

/// `label` と同じ。親子の字下げを `lift` 段だけ減らす(navigation.parent-child-away-mark: まとまりの見出しを
/// 出さないガントは、添えた薄い親の分を字下げしない)。
pub(crate) fn label_in(app: &App, row: &RowId, lift: usize) -> String {
    // SR-29・SR-46: `.md` を除き、フォルダは note_path に従う(既定は共通のフォルダを除く)。file.name の列が
    // あるときと off のときは名前は出さず、印だけ。
    let name = if label_hidden(app) {
        String::new()
    } else {
        note_name(app, row)
    };
    label_around(app, row, lift, name)
}

/// 名前 `name` に、親子の字下げと ▾・▸、WBS の番号と進み具合、子の数、`~` と `!` の印を付ける。
fn label_around(app: &App, row: &RowId, lift: usize, name: String) -> String {
    let (head, name, tail) = label_parts(app, row, lift, name, true);
    format!("{head}{name}{tail}")
}

/// 木の線の字(どれも2桁)。`│` などは East Asian Ambiguous なので、`ambiguous_wide`(CV-6)と ASCII の枠では
/// ASCII の字にする(列の区切り線 `col_sep` と同じ決まり)。
struct TreeChars {
    /// 下に兄弟が続く行の枝。
    tee: &'static str,
    /// 最後の兄弟の枝。
    last: &'static str,
    /// 上の段の兄弟が下に続くときの縦の線。
    pipe: &'static str,
    /// 子の無い行の、▾/▸ の所に引く線。
    leaf: &'static str,
}

fn tree_chars(app: &App) -> TreeChars {
    if app.ambiguous_wide || app.style.frames == mdgrid::style::Frames::Ascii {
        TreeChars {
            tee: "|-",
            last: "`-",
            pipe: "| ",
            leaf: "- ",
        }
    } else {
        TreeChars {
            tee: "├─",
            last: "└─",
            pipe: "│ ",
            leaf: "─ ",
        }
    }
}

/// navigation.parent-child-lines: 深さ `depth`(1以上)の行 `row` の名前の前の木の線(深さ1つごとに2桁)。
/// 上の段は、その段の祖先に下の兄弟が続けば `│ `、無ければ空き。自分の段は、下に兄弟が続けば `├─`、最後なら `└─`。
/// `cont` は、折り返した行の2行目より下の線(自分の段は、下に兄弟が続けば `│ `、無ければ空き)。
fn tree_guides(app: &App, row: &RowId, depth: usize, cont: bool) -> String {
    let chars = tree_chars(app);
    let Some(at) = app.rows.iter().position(|r| r == row) else {
        return "  ".repeat(depth);
    };
    // 同じまとまりの中だけを見る。
    let end = app
        .groups
        .iter()
        .find(|(_, range)| range.contains(&at))
        .map_or(app.rows.len(), |(_, range)| range.end);
    // 祖先の並び(chain[k] は深さ k の祖先。親が今のまとまりに無い段は None)。
    let mut chain: Vec<Option<&RowId>> = vec![None; depth + 1];
    chain[depth] = Some(row);
    for k in (1..=depth).rev() {
        chain[k - 1] = chain[k].and_then(|r| app.tree.get(r)?.parent.as_ref());
    }
    let parent_of = |r: Option<&RowId>| r.and_then(|r| app.tree.get(r)?.parent.as_ref());
    // 段 k の祖先(か自分)に、下の兄弟が続くか: 後ろの行で深さが k 以下の最初の行が、同じ親の深さ k の行。
    let more = |k: usize| {
        let next = app.rows[at + 1..end]
            .iter()
            .find(|r| app.tree.get(*r).is_none_or(|n| n.depth <= k));
        next.is_some_and(|r| {
            app.tree.get(r).is_some_and(|n| n.depth == k)
                && parent_of(Some(r)) == parent_of(chain[k])
                // 別の親を薄い行で添えた行は、別の親の下の始まり。
                && !app.tree_ghosts.contains_key(r)
        })
    };
    let mut out = String::new();
    for k in 1..depth {
        out.push_str(if more(k) { chars.pipe } else { "  " });
    }
    out.push_str(match (cont, more(depth)) {
        (false, true) => chars.tee,
        (false, false) => chars.last,
        (true, true) => chars.pipe,
        (true, false) => "  ",
    });
    out
}

/// navigation.parent-child-lines: 高さが2行より多い行の、2行目より下の名前の欄の頭(幅 `hw`)。親子の線を出して
/// いれば、上の段の `│` と、下に兄弟が続く自分の段の `│`、開いている親の ▾ の下の `│` を続ける。ほかは空き。
fn label_cont(app: &App, row: &RowId, hw: usize) -> String {
    let blank = " ".repeat(hw);
    let Some(n) = app.tree.get(row) else {
        return blank;
    };
    if !app.shows(mdgrid::display::Item::TreeLines) {
        return blank;
    }
    let mut out = String::new();
    // 1行目の `!`・`~` の印の幅。
    let flag = app.changes.external(row) || app.src.mark(row).is_some();
    if flag {
        out.push(' ');
    }
    if app.held.contains(row) {
        out.push_str(&" ".repeat(width(&HELD_MARK.to_string())));
    }
    out.push_str(group_indent(app));
    if n.depth > 0 {
        out.push_str(&tree_guides(app, row, n.depth, true));
    }
    // 開いている親の下には子が続く(子の `├─` は親の ▾ の真下)。
    if n.has_kids && !app.tree_folded.contains(row) {
        out.push_str(tree_chars(app).pipe);
    }
    fit(&out, hw, Align::Left)
}

/// navigation.group-rows-indent: まとまりに分けた表で、行の名前の欄の頭に入れる字下げ(見出しの ▾/▸ の2桁ぶん)。
/// まとまりの無い表では空。
fn group_indent(app: &App) -> &'static str {
    if app.groups.is_empty() {
        ""
    } else {
        "  "
    }
}

/// 名前の欄の字を、名前の前(`!`・`~` の印・字下げ・▾/▸・WBS の番号)・名前・名前の後(子の数・WBS の進み具合)に
/// 分けたもの。
/// `grouped` は、まとまりの見出しを出す画面(表)か。見出しを出さないガントは false。
fn label_parts(
    app: &App,
    row: &RowId,
    lift: usize,
    name: String,
    grouped: bool,
) -> (String, String, String) {
    let flag = app.changes.external(row) || app.src.mark(row).is_some();
    let mut head = String::new();
    if flag {
        head.push('!');
    }
    if app.held.contains(row) {
        head.push(HELD_MARK);
    }
    if grouped {
        head.push_str(group_indent(app));
    }
    let mut tail = String::new();
    // NV-27: 親子で並べていれば、深さ1つごとに2桁字下げし、子を持つ行に ▾(開いている)か ▸(畳んでいる)。
    // navigation.parent-child-indent: 子の無い行も印の2桁を空けて兄弟の名前の頭をそろえ、子の名前を親の名前より
    // 右に出す。
    if let Some(n) = app.tree.get(row) {
        // navigation.parent-child-lines: 表では、字下げの所に木の線を引く(ガントは字下げのまま)。
        let guides = (grouped && app.shows(mdgrid::display::Item::TreeLines) && n.depth > 0)
            .then(|| tree_guides(app, row, n.depth, false));
        let mark = match (n.has_kids, app.tree_folded.contains(row)) {
            (false, _) if guides.is_some() => tree_chars(app).leaf,
            (false, _) => "  ",
            (true, false) => "▾ ",
            (true, true) => "▸ ",
        };
        match guides {
            Some(g) => head.push_str(&g),
            None => head.push_str(&"  ".repeat(n.depth.saturating_sub(lift))),
        }
        head.push_str(mark);
        let num = app.wbs_num.get(row);
        // NV-28: WBS の番号を名前の前に。
        if let Some(num) = num {
            head.push_str(&format!("{num} "));
        }
        // navigation.parent-child-count: 名前のすぐあとに、その下に並ぶ直の子の数(名前を出さない設定では数だけ)。
        if n.kids > 0 {
            if !name.is_empty() {
                tail.push(' ');
            }
            tail.push_str(&format!("({})", n.kids));
        }
        // NV-28: 子のある行は進み具合、子の無い行は対応表のラベルをあとに。
        if num.is_some() {
            let more = match app.wbs_pct.get(row) {
                Some(p) => Some(format!("{p}%")),
                None => app.settings.wbs.as_ref().and_then(|w| {
                    let Some(mdgrid::source::Value::Str(v)) = app.prop(row, &w.key) else {
                        return None;
                    };
                    w.of(v.trim())
                        .filter(|m| !m.label.is_empty())
                        .map(|m| sanitize(&m.label))
                }),
            };
            if let Some(t) = more {
                tail.push_str(&format!(" · {t}"));
            }
        }
    }
    (head, name, tail)
}

/// 行の名前の欄の字を幅 `w` に収めたもの。入らなければ名前のほうを `…` で切り、名前の後(子の数・進み具合)を残す
/// (navigation.parent-child-count)。名前の後を残すと名前が1字も入らないときは、全体を切る。
pub(crate) fn label_fit(app: &App, row: &RowId, lift: usize, named: bool, w: usize) -> String {
    let name = if named {
        label_name_always(app, row)
    } else if label_hidden(app) {
        String::new()
    } else {
        note_name(app, row)
    };
    // ガント(`named`)はまとまりの見出しを出さないので、まとまりの字下げをしない。
    let (head, name, tail) = label_parts(app, row, lift, name, !named);
    let full = format!("{head}{name}{tail}");
    if width(&full) <= w || tail.is_empty() {
        return fit(&full, w, Align::Left);
    }
    let room = w.saturating_sub(width(&head) + width(&tail));
    if room < 2 {
        return fit(&full, w, Align::Left);
    }
    fit(
        &format!("{head}{}{tail}", fit(&name, room, Align::Left)),
        w,
        Align::Left,
    )
}

/// cell-view.row-lines-note-name: 表の行の名前の欄の字を、幅 `w` で折り返した行(最大 `max` 行)。名前の前
/// (印・字下げ・▾/▸・WBS の番号)は1行目だけに出し、2行目より下はその幅だけ空けて名前の頭をそろえる。
/// 入らなければ最後の行の名前を `…` で切り、名前の後(子の数・進み具合)を残す。1行に入る名前・名前を出さない
/// 表・`max` が 1 のときは `label_fit` の1行。
pub(crate) fn label_lines(app: &App, row: &RowId, w: usize, max: usize) -> Vec<String> {
    let one = || vec![label_fit(app, row, 0, false, w)];
    if max <= 1 || label_hidden(app) || !super::rows::wraps(app, "file.name") {
        return one();
    }
    let (head, name, tail) = label_parts(app, row, 0, note_name(app, row), true);
    let hw = width(&head);
    let room = w.saturating_sub(hw);
    if hw + width(&name) + width(&tail) <= w || room < 2 {
        return one();
    }
    let mut body = super::width::wrap(&format!("{name}{tail}"), room);
    if body.len() > max {
        // 名前の後を残す分と `…` の分を空けて、名前を切る。
        let keep = room.saturating_sub(width(&tail) + width("…"));
        let rest: String = super::width::wrap(&name, room)
            .into_iter()
            .skip(max - 1)
            .collect();
        body.truncate(max - 1);
        body.push(if keep >= 1 {
            format!("{}…{tail}", super::width::take(&rest, keep))
        } else {
            format!("{}…", super::width::take(&rest, room.saturating_sub(1)))
        });
    }
    body.iter()
        .enumerate()
        .map(|(n, t)| {
            let lead = if n == 0 {
                head.clone()
            } else {
                label_cont(app, row, hw)
            };
            fit(&format!("{lead}{t}"), w, Align::Left)
        })
        .collect()
}

/// 名前が1行に収まった行の、2行目より下の名前の欄(幅 `w`)。親子の線だけを続ける。
fn label_cont_line(app: &App, row: &RowId, w: usize) -> String {
    let (head, _, _) = label_parts(app, row, 0, String::new(), true);
    fit(&label_cont(app, row, width(&head)), w, Align::Left)
}

/// ガントの名前の欄の名前(名前を出さない設定でもノートの道筋)。
fn label_name_always(app: &App, row: &RowId) -> String {
    if label_hidden(app) {
        sanitize(&app.src.label(row))
    } else {
        note_name(app, row)
    }
}

/// NV-27: 画面の桁 `x` が、行 `row` の名前の欄の ▾/▸ の印の上か。
pub(crate) fn tree_mark_at(app: &App, row: &RowId, x: usize) -> bool {
    if !app.tree.get(row).is_some_and(|n| n.has_kids) {
        return false;
    }
    let text = label(app, row);
    let Some(at) = text.find(['▾', '▸']) else {
        return false;
    };
    let lay = layout(app);
    let x0 = lay.label_x() + width(&text[..at]);
    // 印が名前の欄に入っていないとき(狭い欄・深い段)は、隣の値のセルを印と取り違えない。
    x0 + 2 <= lay.label_x() + lay.label_w && (x0..x0 + 2).contains(&x)
}

/// 画面の桁 `x` が、行 `row` の名前の欄の、名前の字(字下げ・親子の線・印より右)の上か(SR-19 のクリック)。
pub(crate) fn name_text_at(app: &App, row: &RowId, x: usize) -> bool {
    let lay = layout(app);
    let (head, _, _) = label_parts(app, row, 0, String::new(), true);
    let x0 = lay.label_x() + width(&head);
    (x0..lay.label_x() + lay.label_w).contains(&x)
}

/// navigation.parent-child-away-fold: 画面の (x, y) が、添えた薄い行の ▾/▸ の印の上なら、その行の親。
pub(crate) fn ghost_mark_at(app: &App, x: u16, y: u16) -> Option<RowId> {
    let (x, y) = (x as usize, y as usize);
    let dy = data_y(app);
    if y < dy || y >= dy + app.data_height() {
        return None;
    }
    let g = app.ghost_at(super::rows::slot_at(app, y - dy)?)?;
    let lay = layout(app);
    let x0 = lay.label_x() + width(group_indent(app)) + g.depth * 2;
    (x0 + 2 <= lay.label_x() + lay.label_w && (x0..x0 + 2).contains(&x)).then(|| g.row.clone())
}

pub(crate) fn pending_color(mode: ColorMode) -> Option<Color> {
    match mode {
        ColorMode::None => None,
        ColorMode::Indexed => Some(Color::Indexed(214)),
        ColorMode::Rgb => Some(Color::Rgb(255, 175, 0)),
    }
}

/// 1行の幅をちょうど `w` にそろえる(足りない分を空白で埋める)。
/// はみ出す分は切り詰める(SR-9)。
pub(crate) fn pad(spans: Vec<Span<'static>>, w: usize, style: Style) -> Line<'static> {
    let mut out = Vec::new();
    let mut used = 0;
    for s in spans {
        let sw = width(&s.content);
        if used + sw <= w {
            used += sw;
            out.push(s);
        } else {
            let t = take(&s.content, w - used);
            used += width(&t);
            out.push(Span::styled(t, s.style));
            break;
        }
    }
    if used < w {
        out.push(Span::styled(" ".repeat(w - used), style));
    }
    Line::from(out)
}

/// (x, y) が列の見出しの行か表の行の、列の右の境界(区切りの空白)なら、その列のドラッグ
/// (SR-3・screen.cell-drag-width)。ノートの欄の右の境界なら、ノートの欄のドラッグ(screen.note-column-drag-width)。
pub fn boundary_at(app: &App, x: u16, y: u16) -> Option<Drag> {
    let (y, dy) = (y as usize, data_y(app));
    if y + 1 < dy || y >= dy + app.data_height() {
        return None;
    }
    let (lay, cols) = visible_layout(app);
    let x = x as usize;
    if !label_hidden(app) && x == lay.label_x() + lay.label_w {
        return Some(Drag {
            col: super::grid::NOTE_COL,
            x0: lay.label_x(),
        });
    }
    let mut cx = lay.data_x();
    for &(j, w) in &cols {
        if x == cx + w {
            return Some(Drag { col: j, x0: cx });
        }
        cx += w + 1;
    }
    None
}

/// 見えている列(固定した列のあと左から、幅に収まる分。最後の列は収まる分だけ切って見せる)。
fn visible_cols(app: &App, lay: &Layout) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut x = lay.data_x();
    let frozen = lay.frozen.min(lay.widths.len());
    let order = (0..frozen).chain(app.left.max(frozen)..lay.widths.len());
    for j in order {
        let cw = lay.widths[j];
        if x >= lay.width {
            break;
        }
        let room = lay.width - x;
        if cw > room {
            if room >= 2 {
                out.push((j, room));
            }
            break;
        }
        out.push((j, cw));
        x += cw + 1;
    }
    out
}

fn column_header(app: &App, lay: &Layout, cols: &[(usize, usize)]) -> Line<'static> {
    // SR-33: モダンな見た目では、列の見出しはアクセントの太字(下線なし)、区切りは薄い色。
    let look = super::look::look(app);
    let st = match &look {
        // SR-36: 見出しの下の線(`header`・`grid`)は下線で(行を足さず、表の位置を変えない)。
        Some(l) => match super::look::rules(app) {
            mdgrid::style::Rules::Header | mdgrid::style::Rules::Grid => {
                l.key().add_modifier(Modifier::UNDERLINED)
            }
            _ => l.key(),
        },
        None => Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
    };
    let sep_st = look
        .as_ref()
        .map(super::look::Look::faint)
        .unwrap_or_default();
    // screen.header-lines: 見出しの行だけの区切り線(つかむ所を見せる)。
    let sep = super::display::head_sep(app);
    let cross = look
        .as_ref()
        .filter(|_| super::look::select(app) == Some(mdgrid::style::Select::Cross));
    let mut spans = vec![
        Span::raw(" ".repeat(lay.label_x())),
        Span::styled(
            fit(
                if label_hidden(app) {
                    ""
                } else {
                    LABEL_HEADER.text()
                },
                lay.label_w,
                Align::Left,
            ),
            st,
        ),
    ];
    for &(j, cw) in cols {
        spans.push(Span::styled(sep, sep_st));
        let align = match app.kinds[j] {
            Kind::Number => Align::Right,
            _ => Align::Left,
        };
        let title = head_text(app, &app.cols[j]);
        // SR-36 の十字の選び: 今の列の見出しも淡く塗る。
        let st = match cross {
            Some(l) if j == app.col => st.bg(l.soft_bg),
            _ => st,
        };
        spans.push(Span::styled(fit(&title, cw, align), st));
    }
    pad(spans, lay.width, Style::default())
}

/// 行ごとに変わらない描画の材料(選択の範囲。NV-5)。
pub(crate) struct RowCtx {
    pub span: Option<(usize, usize)>,
    /// cell-view.url-full-target: この行の1行目の、描く行の中の位置。
    pub y: usize,
    /// cell-view.row-lines-height: この行の高さ(全部の列で決めたもの。画面の下で切れていても全部の高さ)。
    /// 右端で切って見せる列が、この高さに入りきらなければ `…` を付ける。
    pub max: usize,
}

/// SR-31: 入力欄の見た目(太字・下線と、色を使うときは地の色)。テーマがあれば選んだセルの地の色。
pub(crate) fn input_style(app: &App) -> Style {
    let st = Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    let bg = super::theme::meaning(app, |p| p.sel_bg).or(match app.color {
        ColorMode::None => None,
        ColorMode::Indexed => Some(Color::Indexed(238)),
        ColorMode::Rgb => Some(Color::Rgb(68, 68, 68)),
    });
    match bg {
        Some(c) => st.bg(c),
        None => st,
    }
}

fn highlight(mode: ColorMode) -> Option<Color> {
    match mode {
        ColorMode::None => None,
        ColorMode::Indexed => Some(Color::Indexed(24)),
        ColorMode::Rgb => Some(Color::Rgb(0, 95, 135)),
    }
}

/// 選んだ行(印か v の範囲)か(NV-5)。
fn is_selected(app: &App, ctx: &RowCtx, i: usize, row: &RowId) -> bool {
    app.marked.contains(row) || ctx.span.is_some_and(|(a, b)| a <= i && i <= b)
}

fn data_row(
    app: &App,
    lay: &Layout,
    cols: &[(usize, usize)],
    i: usize,
    row: &RowId,
    ctx: &RowCtx,
    k: usize,
) -> Vec<Line<'static>> {
    let sel_row = i == app.row;
    // 左の1桁: 選んだ行(NV-5)は `+`、今の行は `>`。
    let lead = if is_selected(app, ctx, i, row) {
        "+"
    } else if sel_row {
        ">"
    } else {
        " "
    };
    let mut label_st = if sel_row {
        Style::default().add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    // NV-8 の `*`: 同じ値の行は名前に下線(と色)。NV-1: 名前の一致にも下線。
    let same_row = app
        .same_mark
        .as_ref()
        .is_some_and(|(c, v)| app.plain(row, c) == *v);
    if same_row || app.search_hit(row, None) {
        label_st = label_st.add_modifier(Modifier::UNDERLINED);
        if let Some(c) = super::theme::meaning(app, |p| p.hl_bg).or(highlight(app.color)) {
            label_st = label_st.bg(c);
        }
    }
    // SR-33: モダンな見た目では、今の行を背景の色で塗り、印はアクセントの色、今のセルは札にする。
    let look = super::look::look(app);
    let lead_st = match &look {
        Some(l) if sel_row || lead == "+" => l.key(),
        _ => Style::default(),
    };
    let sep_st = look
        .as_ref()
        .map(super::look::Look::faint)
        .unwrap_or_default();
    // SR-36: 選びの形。印の文字は変えない(SR-33)。
    let select = super::look::select(app);
    use mdgrid::style::Select;
    let mut spans = vec![Span::styled(lead, lead_st)];
    // SR-20: 行番号。
    spans.extend(num_span(app, lay, i));
    // cell-view.row-lines-note-name: 伸ばせるときは、名前も欄の幅で折り返す(1行に入る名前は今までどおり)。
    let names = label_lines(app, row, lay.label_w, ctx.max.max(1));
    spans.push(Span::styled(names[0].clone(), label_st));
    let edit = if sel_row && app.note.flow.is_none() {
        input_box(app, lay, cols)
    } else {
        None
    };
    let sep = col_sep(app);
    // CV-8: 2行目より下の行。左の欄の行の印・行番号は空け、名前とセルは折り返した続き。
    let max = ctx.max.max(1);
    let mut more: Vec<Vec<Span<'static>>> = (1..k)
        .map(|n| {
            let name = match names.get(n) {
                Some(t) => Span::styled(t.clone(), label_st),
                // 名前が折り返さなくても、ほかの列で高くなった行は、親子の線を続ける。
                None => Span::styled(label_cont_line(app, row, lay.label_w), label_st),
            };
            vec![Span::raw(" ".repeat(lay.label_x())), name]
        })
        .collect();
    // 入力ボックスが列より広く右の列に重なれば、1行目はそこまで(2行目より下は続ける)。
    let mut covered = false;
    let mut next_x = lay.data_x();
    for &(j, cw) in cols {
        let cell_x = next_x;
        next_x += cw + 1;
        for m in &mut more {
            m.push(Span::styled(sep, sep_st));
        }
        let mut cell = vec![Span::styled(sep, sep_st)];
        // SR-36: 候補から選んでいる間(まだ打っていない)は、セルを部品の形のまま見せる
        // (丸い札が、押したとたんに四角い入力の欄に変わらないように)。打ち始めたら入力の欄。
        let picking =
            app.input.as_ref().is_some_and(|i| {
                i.list.is_some() && i.text == i.initial && sel_row && j == app.col
            }) && matches!(
                select,
                Some(Select::Bar | Select::Cross | Select::Tint | Select::Outline)
            );
        if let Some(b) = edit.as_ref().filter(|_| j == app.col && !picking) {
            // 入力ボックス(CE-1)。値より広ければ右の列に重ねて広げる。SR-31: 地の色で欄と分かるように
            // (色を使わないときは太字と下線だけ。太字と下線はテーマの強い色の目印。SR-26)。
            let st = input_style(app);
            cell.push(Span::styled(fit(&b.text, b.w, Align::Left), st));
            for m in &mut more {
                m.push(Span::raw(" ".repeat(cw)));
            }
            if !covered {
                spans.extend(cell);
            }
            covered |= b.w != cw;
            continue;
        }
        let s = shown(app, row, &app.cols[j]);
        let mut st = Style::default();
        if s.null || s.locked.is_some() || s.unsupported.is_some() {
            st = st.add_modifier(Modifier::DIM);
        }
        if s.pending {
            if let Some(c) = super::theme::meaning(app, |p| p.pending).or(pending_color(app.color))
            {
                st = st.fg(c);
            }
        }
        // NV-1 の検索の一致と NV-8 の同じ値は下線(と色)。
        let same = same_row
            && app
                .same_mark
                .as_ref()
                .is_some_and(|(c, _)| *c == app.cols[j]);
        if same
            || app
                .search
                .as_ref()
                .is_some_and(|q| super::nav::search_matches(app, q, row, &app.cols[j], &s.text))
        {
            st = st.add_modifier(Modifier::UNDERLINED);
            if let Some(c) = super::theme::meaning(app, |p| p.hl_bg).or(highlight(app.color)) {
                st = st.bg(c);
            }
        }
        if sel_row && j == app.col {
            st = match (&look, select) {
                (Some(l), Some(Select::Bar | Select::Outline)) => st
                    .fg(l.accent)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
                (Some(_), Some(Select::Tint)) => {
                    st.add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
                }
                (Some(_), Some(Select::Reverse)) | (None, _) => st.add_modifier(Modifier::REVERSED),
                (Some(l), _) => st.patch(l.pill()),
            };
        } else if let (Some(l), Some(Select::Cross), true) = (&look, select, j == app.col) {
            // 十字の選び: 今の列を、どの行でも淡く塗る。
            st = st.bg(l.soft_bg);
        }
        // SR-35・SR-36: 部品。選んでいるセルも部品の形のまま描き、選びの見た目(太字・下線)を重ねる
        // (丸い札が選んだときだけ四角い塗りに変わらないように)。塗る選び(fill)と反転は今までどおり文字で。
        let keep_parts = !(sel_row && j == app.col)
            || matches!(
                select,
                Some(Select::Bar | Select::Cross | Select::Tint | Select::Outline)
            );
        match &s.part {
            CellPart::Chips { items, list, mark } if keep_parts => {
                // CV-8: 札は1行のまま。
                chip_spans(app, items, *list, mark, cw, st, &mut cell);
                for m in &mut more {
                    m.push(Span::styled(" ".repeat(cw), blank(st)));
                }
                if !covered {
                    spans.extend(cell);
                }
                continue;
            }
            CellPart::Link if !(sel_row && j == app.col) => {
                st = st.fg(look.as_ref().map_or(Color::Cyan, |l| l.accent));
            }
            _ => {}
        }
        // CV-8: 伸ばせるときは折り返した行(0 では `s.text` の1行)。
        let align = align_of(app.kinds[j]);
        let cl = cell_lines(app, &s, row, &app.cols[j], cw, max);
        // cell-view.url-full-target: URL のセルは、切った文字にも折り返した行にも、全体の URL を行き先に付ける。
        if s.text.contains("://") {
            if let Some(url) = app.link_url(&app.plain(row, &app.cols[j])) {
                for (n, t) in cl.iter().enumerate().take(k.max(1)) {
                    if n > 0 || !covered {
                        app.url_spots
                            .push(cell_x, ctx.y + n, fit(t, cw, align), &url);
                    }
                }
            }
        }
        // routine.rule-type-table: 添える文字(次の回の日)は、値のあとに薄い字で、入るときだけ。
        let hint = match &s.part {
            CellPart::Hint(h) => Some(format!(" {h}")),
            _ => None,
        };
        let used = width(&cl[0]);
        match hint.filter(|h| used + width(h) <= cw) {
            Some(h) => {
                cell.push(Span::styled(cl[0].clone(), st));
                let faint = super::look::look(app).as_ref().map_or(
                    Style::default().add_modifier(Modifier::DIM),
                    super::look::Look::faint,
                );
                cell.push(Span::styled(
                    fit(&h, cw - used, Align::Left),
                    st.patch(faint),
                ));
            }
            None => cell.push(Span::styled(fit(&cl[0], cw, align), st)),
        }
        for (n, m) in more.iter_mut().enumerate() {
            m.push(match cl.get(n + 1) {
                Some(t) => Span::styled(fit(t, cw, align), st),
                None => Span::styled(" ".repeat(cw), blank(st)),
            });
        }
        if !covered {
            spans.extend(cell);
        }
    }
    // SR-36: 今の行を塗る(`outline`・`reverse` は塗らない)。CV-8: 伸ばした行は高さ全部に。
    let tint_row = !matches!(select, Some(Select::Outline | Select::Reverse));
    std::iter::once(spans)
        .chain(more)
        .map(|spans| {
            let line = pad(spans, lay.width, Style::default());
            if let (true, true, Some(l)) = (sel_row, tint_row, &look) {
                return line.style(Style::default().bg(l.sel_bg));
            }
            // SR-20・SR-15: 一行おきの色。
            zebra(app, i, line)
        })
        .collect()
}

/// CV-8: 伸ばした行の、文字の無い所の見た目(セルの色は残し、下線は引かない)。
fn blank(st: Style) -> Style {
    st.remove_modifier(Modifier::UNDERLINED)
}

/// SR-35・SR-36: 値の部品の並びを幅 `cw` に描く(部品ごとに色)。入らない要素は途中で切らず、残りの数を
/// `+N` で示す(1つ目の要素は、単独で入れば丸ごと、入らなければ列の幅いっぱいに `…` で切って見せる。+N は
/// 入る余地があるときだけ)。残りは `st` の空白。要素は (値, 見せる文字)(navigation.value-labels-cells)。
/// セルの印 `mark`(`!` など)は部品の前に `st` の文字で出す(cell-view.marks-on-parts)。
pub(crate) fn chip_spans(
    app: &App,
    items: &[(String, String)],
    list: bool,
    mark: &str,
    cw: usize,
    st: Style,
    spans: &mut Vec<Span<'static>>,
) {
    let Some(parts) = super::chips::parts_named(app, items, list) else {
        let shown: Vec<&str> = items.iter().map(|(_, t)| t.as_str()).collect();
        spans.push(Span::styled(
            fit(
                &sanitize(&format!("{mark}{}", shown.join(", "))),
                cw,
                Align::Left,
            ),
            st,
        ));
        return;
    };
    let mark = take(mark, cw);
    let mark_w = width(&mark);
    if mark_w > 0 {
        spans.push(Span::styled(mark, st));
    }
    let cw = cw - mark_w;
    let seg_w = |segs: &[super::chips::Seg]| segs.iter().map(|(t, _)| width(t)).sum::<usize>();
    let look = |o: &Option<Style>| o.map_or(st, |x| st.patch(x));
    let mut used = 0;
    let more_w = |rest: usize| {
        if rest == 0 {
            0
        } else {
            1 + width(&format!("+{rest}"))
        }
    };
    let push = |segs: &[super::chips::Seg], room: usize, spans: &mut Vec<Span<'static>>| {
        // 幅 `room` まで描く(入らない切れは `…` で切る)。描いた幅を返す。
        let mut w = 0;
        for (t, o) in segs {
            if w >= room {
                break;
            }
            let t = if w + width(t) <= room {
                t.clone()
            } else {
                fit(t, room - w, Align::Left)
            };
            w += width(&t);
            spans.push(Span::styled(t, look(o)));
        }
        w
    };
    let lead_w = seg_w(&parts.lead);
    let sep_w = seg_w(&parts.sep);
    for (k, item) in parts.items.iter().enumerate() {
        let head = if k == 0 { &parts.lead } else { &parts.sep };
        let head_w = if k == 0 { lead_w } else { sep_w };
        let iw = seg_w(item);
        let rest = items.len() - k - 1;
        // この要素のあとに +N が要れば、その幅も取っておく。
        let fits = used + head_w + iw + more_w(rest) <= cw;
        // 1つ目の要素は、+N の幅が取れなくても単独で入るなら丸ごと見せる(読める要素を優先)。
        let whole = fits || (k == 0 && used + head_w + iw <= cw);
        if !fits && k > 0 {
            let more = format!(" +{}", items.len() - k);
            if used + width(&more) <= cw {
                used += width(&more);
                spans.push(Span::styled(more, st.add_modifier(Modifier::DIM)));
            }
            break;
        }
        if used >= cw {
            break;
        }
        used += push(head, cw - used, spans);
        if used >= cw {
            break;
        }
        // 1つ目の要素が単独でも入らない: 列の幅を全部使って切って見せる(+N は出さない)。
        used += push(item, cw - used, spans);
        if !fits {
            let more = format!(" +{rest}");
            if whole && rest > 0 && used + width(&more) <= cw {
                used += width(&more);
                spans.push(Span::styled(more, st.add_modifier(Modifier::DIM)));
            }
            break;
        }
    }
    if used < cw {
        spans.push(Span::styled(" ".repeat(cw - used), st));
    }
}

/// SR-48: 計算の列の見出しの頭の印(関数の f。East Asian Width が N で、どの端末でも幅1)。
pub(crate) const FORMULA_MARK: &str = "\u{192}";

/// SR-35: 列の見出しの文字(色を使う表示で、設定が許せば型の印を前に)。幅もこれで数える。
pub(crate) fn head_text(app: &App, col: &str) -> String {
    let title = sanitize(&app.head_title(col));
    // SR-48: 計算の列は、色や設定に依らず頭に ƒ(幅1)を付けて、ノートのキーの列と見分けられるようにする。
    if col.starts_with("formula.") {
        return format!("{FORMULA_MARK} {title}");
    }
    if !app.style.icons || !app.rich(col, mdgrid::cells::Part::Icons) {
        return title;
    }
    let kind = app.kind_of(col);
    match kind_mark(app, kind, kind == Kind::Text && app.is_select(col)) {
        Some(m) => format!("{m} {title}"),
        None => title,
    }
}

/// SR-35: 型の印の字(列の見出しと、関係マップの箱の列。relations.map-column-types)。`select` は札の列か。
/// ただの文字の列は None。
pub(crate) fn kind_mark(app: &App, kind: Kind, select: bool) -> Option<&'static str> {
    // SR-45: 記号は glyphs.rs(設定でアイコン用のフォントの記号)。
    use super::glyphs::{glyph, nerd_on, Glyph};
    match kind {
        Kind::Number => Some(glyph(app, Glyph::Number)),
        Kind::Date => Some(glyph(app, Glyph::Date)),
        Kind::DateTime => Some(glyph(app, Glyph::DateTime)),
        Kind::Checkbox if nerd_on(app) => Some(glyph(app, Glyph::Check)),
        Kind::Checkbox => Some(super::cell::check_marks(app.style.check).map_or("✓", |m| m.0)),
        Kind::List => Some(glyph(app, Glyph::List)),
        Kind::Text if select => Some(glyph(app, Glyph::Select)),
        Kind::Text | Kind::Recurrence => None,
    }
}

/// 区切りの線の字の色(モダンな見た目では薄い字、ほかは端末の字のまま)。
fn faint_of(app: &App) -> Style {
    super::look::look(app)
        .as_ref()
        .map(super::look::Look::faint)
        .unwrap_or_default()
}

/// groupBy の見出しの行(BV-5・SR-2): `▾ 列: 値(件数)`、畳んだら `▸`。
/// まとまり `g` の見出しの字(選んでいれば頭に `>`)。値をセルと同じ部品で描くまとまりは、部品の字
/// (navigation.group-heading-parts)。まとまりが無ければ None。
fn heading_text(app: &App, selected: bool, g: usize) -> Option<String> {
    let (before, value, after) = heading_split(app, selected, g)?;
    let value = heading_parts(app, g).map_or(value, |p| p.text());
    Some(format!("{before}{value}{after}"))
}

/// まとまり `g` の見出しの字を、値の前・値(無害にした字)・値の後に分けたもの。まとまりが無ければ None。
fn heading_split(app: &App, selected: bool, g: usize) -> Option<(String, String, String)> {
    const AT: &str = "\u{0}";
    let (h, range) = app.groups.get(g)?;
    let open = !app.folded.contains(h);
    let by = app.group_title().map(|t| format!("{}: ", sanitize(&t)));
    // navigation.group-values-icon: 列の決まりに字と名前があれば「字 名前」。
    // REL-2: リンクの値のまとまりは、セルと同じに行き先の名前で見せる(まとまりの最初の行から解く)。
    let shown = app
        .group_shown(g)
        .or_else(|| app.rows.get(range.start).and_then(|r| app.link_label(r, h)))
        .unwrap_or_else(|| h.clone());
    let full = Msg::HeadingRow.fill(&[
        &if selected { ">" } else { " " },
        &if open { "▾" } else { "▸" },
        &by.unwrap_or_default(),
        &AT,
        &range.len(),
    ]);
    let (before, after) = full.split_once(AT)?;
    Some((before.to_string(), sanitize(&shown), after.to_string()))
}

/// navigation.group-heading-parts: まとまり `g` の見出しの値を、その列のセルと同じ部品(札の形と値の色)にしたもの
/// (セルの頭の空きは除く)。セルが部品にしない値(部品を文字のままにする設定・色を使わない表示・札にしない列)と、
/// 値の無い行のまとまり・リンクの値(行き先の名前で見せる)は None(文字で描く)。
fn heading_parts(app: &App, g: usize) -> Option<super::chips::Parts> {
    use mdgrid::source::Value;
    let (h, range) = app.groups.get(g)?;
    let col = app.group_col()?;
    let first = app.rows.get(range.start)?;
    let v = app.setting_value(first, &col);
    if mdgrid::settings::value_keys(v.as_ref()) == [None] || app.link_label(first, h).is_some() {
        return None;
    }
    // セルの部品の決め方(cell::rich_text)と同じ: リストは要素の札、文字は札の列、数は札を強いた列だけ。
    let list = match v {
        Some(Value::List(_)) => true,
        Some(Value::Str(_)) => false,
        Some(Value::Int(_) | Value::Float(_)) if app.cells.forced_chip(&col) => false,
        _ => return None,
    };
    let shown = app.group_shown(g).unwrap_or_else(|| h.clone());
    value_parts(app, &col, h, &shown, list)
}

/// navigation.group-heading-parts: 列 `col` の値 `key`(見せる字は `shown`)を、その列のセルと同じ部品(札の形と値の
/// 色)にしたもの(セルの頭の空きは除く)。`list` はリストの列の要素か。セルが部品にしない列(部品を文字のままにする
/// 設定・色を使わない表示・札にしない列)では None。まとまりの見出しとカンバンのレーンの題で使う。
pub(crate) fn value_parts(
    app: &App,
    col: &str,
    key: &str,
    shown: &str,
    list: bool,
) -> Option<super::chips::Parts> {
    let on = if list {
        app.rich(col, mdgrid::cells::Part::Chips)
    } else {
        app.is_select(col)
    };
    if !on {
        return None;
    }
    let mut p = super::chips::parts_named(app, &[(key.to_string(), shown.to_string())], list)?;
    p.lead.clear();
    Some(p)
}

/// 選んだ見出し・レーンの題でも値を部品で描くか(セルと同じく、塗る選びと反転では文字のまま。部品の色が選びの塗りに
/// 埋もれないように)。
pub(crate) fn parts_when_selected(app: &App) -> bool {
    use mdgrid::style::Select;
    matches!(
        super::look::select(app),
        Some(Select::Bar | Select::Cross | Select::Tint | Select::Outline)
    )
}

/// まとまりの見出しの行。base-view.summaries-per-group: 集計のあるビューでは、見出しの字を最初の小計の列の手前
/// までに置き(入らなければ `…` で切る)、まとまりの小計を表の列の位置にそろえて出す(数の列は右寄せ。集計の行と同じ)。
/// navigation.parent-child-away-mark: 別のまとまりにある親を、子の上に添えた薄い行。左の端は `^`、名前の欄は
/// そのまとまりの中の深さの字下げと ▾/▸(と WBS の番号・進み具合)のあとに親の名前を薄い字で出し、ほかのセルは空ける。
fn ghost_row(app: &App, lay: &Layout, g: &super::grid::Ghost, w: usize) -> Line<'static> {
    let dim = Style::default().add_modifier(Modifier::DIM);
    let (head, name, tail) = ghost_parts(app, g);
    let full = format!("{head}{name}{tail}");
    // navigation.parent-child-count: 入らなければ名前のほうを切り、子の数と進み具合を残す(行と同じ)。
    let room = lay.label_w.saturating_sub(width(&head) + width(&tail));
    let text = if width(&full) <= lay.label_w || tail.is_empty() || room < 2 {
        fit(&full, lay.label_w, Align::Left)
    } else {
        fit(
            &format!("{head}{}{tail}", fit(&name, room, Align::Left)),
            lay.label_w,
            Align::Left,
        )
    };
    let lead_w = lay.label_x().saturating_sub(width(GHOST_MARK));
    let spans = vec![
        Span::styled(GHOST_MARK, dim),
        Span::raw(" ".repeat(lead_w)),
        Span::styled(text, dim),
    ];
    pad(spans, w, Style::default())
}

/// 添えた薄い行の名前の欄の字(字下げ・▾/▸・WBS の番号・子の数・進み具合と親の名前)。
fn ghost_text(app: &App, g: &super::grid::Ghost) -> String {
    let (head, name, tail) = ghost_parts(app, g);
    format!("{head}{name}{tail}")
}

/// 添えた薄い行の名前の欄の字を、名前の前(字下げ・▾/▸・WBS の番号)・名前・名前の後(子の数・進み具合)に分けたもの。
fn ghost_parts(app: &App, g: &super::grid::Ghost) -> (String, String, String) {
    let mark = if app.tree_folded.contains(&g.row) {
        "▸ "
    } else {
        "▾ "
    };
    let name = if label_hidden(app) {
        String::new()
    } else {
        note_name(app, &g.row)
    };
    // navigation.group-rows-indent: 添えた行も、まとまりの下の行と同じだけ字下げする(添えた行はまとまりのある表だけ)。
    // navigation.parent-child-lines: 深さのある添えた行(祖先の下の親)は、上の添えた行からの枝。
    let lead = if g.depth > 0 && app.shows(mdgrid::display::Item::TreeLines) {
        format!("{}{}", "  ".repeat(g.depth - 1), tree_chars(app).last)
    } else {
        "  ".repeat(g.depth)
    };
    let mut head = format!("{}{lead}{mark}", group_indent(app));
    if let Some(num) = &g.num {
        head.push_str(&format!("{num} "));
    }
    let mut tail = String::new();
    // navigation.parent-child-count: 添えた行も、その下に並ぶ直の子の数を名前のあとに。
    if g.kids > 0 {
        if !name.is_empty() {
            tail.push(' ');
        }
        tail.push_str(&format!("({})", g.kids));
    }
    if let (Some(_), Some(p)) = (&g.num, g.pct) {
        tail.push_str(&format!(" · {p}%"));
    }
    (head, name, tail)
}

fn heading_row(
    app: &App,
    lay: &Layout,
    cols: &[(usize, usize)],
    i: usize,
    g: usize,
    w: usize,
) -> Line<'static> {
    let selected = i == app.row;
    let Some((before, value, after)) = heading_split(app, selected, g) else {
        return Line::from(" ".repeat(w));
    };
    let mut st = Style::default().add_modifier(Modifier::BOLD);
    // navigation.group-separator: 見出しの行の区切りの形。
    let sep = super::look::groups(app);
    if sep == mdgrid::style::Groups::Band {
        if let Some(l) = super::look::look(app) {
            st = st.bg(l.soft_bg);
        }
    }
    if selected {
        st = match super::look::look(app) {
            Some(l) => st.patch(l.selected()),
            None => st.add_modifier(Modifier::REVERSED),
        };
    }
    // navigation.group-heading-parts: 値はセルと同じ部品で描く。選んだ見出しは、セルと同じく、塗る選びと反転では
    // 文字のまま(部品の色が選びの塗りに埋もれないように)。
    let keep = !selected || parts_when_selected(app);
    let parts = heading_parts(app, g).filter(|_| keep);
    let text = format!(
        "{before}{}{after}",
        parts
            .as_ref()
            .map_or_else(|| value.clone(), super::chips::Parts::text)
    );
    // 見出しの字を幅 `room` に収めた切れ(部品が無ければ今までどおり1つの切れ)。
    let head = |room: usize| -> Vec<Span<'static>> {
        let Some(p) = &parts else {
            return vec![Span::styled(fit(&text, room, Align::Left), st)];
        };
        let mut v = vec![Span::styled(before.clone(), st)];
        for (t, o) in p.items.iter().flatten() {
            v.push(Span::styled(t.clone(), o.map_or(st, |x| st.patch(x))));
        }
        v.push(Span::styled(after.clone(), st));
        pad(v, room, st).spans
    };
    // 見えている列の左の端の桁と、その列の小計。
    let mut x = lay.data_x();
    let placed: Vec<(usize, usize, Option<String>)> = cols
        .iter()
        .map(|&(j, cw)| {
            let at = x;
            x += cw + 1;
            let sum = group_summary_text(app, g, &app.cols[j]).map(|t| {
                let align = match app.kinds[j] {
                    Kind::Number => Align::Right,
                    _ => Align::Left,
                };
                fit(&t, cw, align)
            });
            (at, cw, sum)
        })
        .collect();
    let Some(first) = placed
        .iter()
        .find(|(_, _, t)| t.is_some())
        .map(|(at, _, _)| *at)
    else {
        // 見出しの字の右を線で埋める(小計のある見出しは、小計の列を空けるので埋めない)。選んだ見出しは選びの塗り。
        if sep == mdgrid::style::Groups::Fill && !selected {
            let tw = (width(&text) + 1).min(w);
            let mut v = head(tw);
            v.push(Span::styled(
                super::look::rule_char(app).repeat(w - tw),
                faint_of(app),
            ));
            return Line::from(v);
        }
        return Line::from(head(w));
    };
    let mut spans = head(first.saturating_sub(1));
    let mut out = String::new();
    for (at, cw, t) in placed.into_iter().filter(|(at, _, _)| *at >= first) {
        let _ = at;
        out.push(' ');
        out.push_str(&t.unwrap_or_else(|| " ".repeat(cw)));
    }
    spans.push(Span::styled(out, st));
    pad(spans, w, st)
}

/// base-view.summaries-per-group: 小計のあるまとまりの見出しの字が、最初の小計の列の手前に入るように広げた
/// ノートの欄の幅(上限は 1 列の上限 `max`)。ノートの欄を出さない表と、小計の無い表では `label_w` のまま。
fn heading_room(app: &App, label_w: usize, widths: &[usize], num_w: usize, max: usize) -> usize {
    if label_hidden(app) || app.built.group_summaries.iter().all(Vec::is_empty) {
        return label_w;
    }
    let summed = |c: &String| {
        app.built
            .group_summaries
            .iter()
            .any(|gs| gs.iter().any(|(x, _, _)| x == c))
    };
    let Some(first) = app.cols.iter().position(summed) else {
        return label_w;
    };
    let before: usize = widths[..first.min(widths.len())]
        .iter()
        .map(|w| w + 1)
        .sum();
    let need = (0..app.groups.len())
        .filter_map(|g| heading_text(app, false, g))
        .map(|t| width(&t))
        .max()
        .unwrap_or(0);
    // 見出しの字が入る幅: 選択の印 1 桁 + 行番号の欄 + ノートの欄 + 区切り + 小計の列より前の列。
    let have = 1 + num_w + label_w + before;
    if need <= have {
        label_w
    } else {
        (label_w + need - have).min(max.max(label_w))
    }
}

/// 見えている列 `col` の左の端の桁(CE-35 の型の窓の置き場)。見えていなければ None。
pub(crate) fn column_x(app: &App, col: &str) -> Option<usize> {
    let (lay, cols) = visible_layout(app);
    let mut cx = lay.data_x();
    for &(j, w) in &cols {
        if app.cols[j] == col {
            return Some(cx);
        }
        cx += w + 1;
    }
    None
}

/// (x, y) が列の見出しの型の印(SR-35。印の字と後ろの空白)なら、その列の添字(CE-35 のクリック)。
pub fn type_mark_at(app: &App, x: u16, y: u16) -> Option<usize> {
    if y as usize != data_y(app) - 1 {
        return None;
    }
    let (lay, cols) = visible_layout(app);
    let x = x as usize;
    let mut cx = lay.data_x();
    for &(j, w) in &cols {
        // 計算の列の印は型を選べないので、今までどおり並べ替えに当てる。
        let c = &app.cols[j];
        if c.starts_with("file.") || c.starts_with("formula.") {
            cx += w + 1;
            continue;
        }
        let head = head_text(app, &app.cols[j]);
        let title = sanitize(&app.head_title(&app.cols[j]));
        if head != title && app.kinds[j] != Kind::Number {
            // 印は見出しの頭(数の列は右寄せなので、印の位置は見出しの文字の幅から)。
            let mark = head.len() - title.len();
            let mw = width(&head[..mark]);
            if x >= cx && x < cx + mw.min(w) {
                return Some(j);
            }
        } else if head != title {
            let pad = w.saturating_sub(width(&head));
            let mw = width(&head[..head.len() - title.len()]);
            if x >= cx + pad && x < cx + pad + mw {
                return Some(j);
            }
        }
        cx += w + 1;
    }
    None
}

/// (x, y) が列の見出し(境界の空白を除く)なら、その列の添字(NV-3 のクリック)。
pub fn header_at(app: &App, x: u16, y: u16) -> Option<usize> {
    if y as usize != data_y(app) - 1 {
        return None;
    }
    let (lay, cols) = visible_layout(app);
    let x = x as usize;
    let mut cx = lay.data_x();
    for &(j, w) in &cols {
        if x >= cx && x < cx + w {
            return Some(j);
        }
        cx += w + 1;
    }
    None
}

pub(crate) fn visible_layout(app: &App) -> (Layout, Vec<(usize, usize)>) {
    let lay = layout(app);
    let cols = visible_cols(app, &lay);
    (lay, cols)
}

/// (x, y) にある表のセル(行と列の添字)。ノートの列なら今の列(SR-6)。
pub fn hit(app: &App, x: u16, y: u16) -> Option<(usize, usize)> {
    let (x, y) = (x as usize, y as usize);
    let dy = data_y(app);
    if y < dy || y >= dy + app.data_height() {
        return None;
    }
    // CV-8: 伸ばした行の2行目より下も、その行。
    let i = super::rows::slot_at(app, y - dy)?;
    // SR-30: 見出しの上の空きと、添えた薄い行(navigation.parent-child-away-mark)は選べない。
    if i >= app.slots.len() || app.slots[i] == Slot::Gap {
        return None;
    }
    let (lay, cols) = visible_layout(app);
    let mut cx = lay.data_x();
    for &(j, w) in &cols {
        if x >= cx && x < cx + w {
            return Some((i, j));
        }
        cx += w + 1;
    }
    (x < lay.data_x()).then_some((i, app.col))
}

/// 画面の全部の行。各行の幅はちょうど `w`。
pub fn render(app: &App, w: usize, h: usize) -> Vec<Line<'static>> {
    set_ambiguous_wide(app.ambiguous_wide);
    if app.mode == Mode::Help {
        return super::help::render_help(app, w, h);
    }
    if super::bands::on_relmap(app) {
        return super::relmap::render(app, w, h);
    }
    if super::bands::on_tree(app) {
        return super::folder_tree::render(app, w, h);
    }
    if super::bands::on_gantt(app) {
        return super::gantt::render(app, w, h);
    }
    if super::bands::on_kanban(app) {
        return super::kanban::render(app, w, h);
    }
    if super::bands::on_chart(app) {
        return super::chart::render(app, w, h);
    }
    if let (Mode::Confirm, Some(r)) = (app.mode, &app.review) {
        return render_review(app, r, w, h);
    }
    if app.detail.is_some() && matches!(app.mode, Mode::Detail | Mode::Edit | Mode::ListPick) {
        return super::detail::render_detail(app, w, h);
    }
    if app.draft.is_some() && matches!(app.mode, Mode::Settings | Mode::SettingsText) {
        return super::settings_view::render_settings(app, w, h);
    }
    let lay = layout(app);
    let lay = Layout { width: w, ..lay };
    let cols = visible_cols(app, &lay);
    // SR-1: ヘッダーの上の余白(`display.top_padding`)。
    let mut lines = super::bands::top_lines(app, w);
    lines.push(header(app, w));
    // SR-1・NV-23: ビューの帯(タブ・検索の欄・ボタン)。タブと欄を両方隠せば出さない(`[` `]`・`\\` は効く)。
    if tab_rows(app) > 0 {
        lines.extend(view_bar_lines(app, w));
    }
    // NV-16: 効いている設定の帯(検索の欄の下)。無ければ出さない。
    if chip_rows(app) > 0 {
        lines.push(chips(app, w));
    }
    lines.push(column_header(app, &lay, &cols));
    let data_h = table_height(app, h);
    let mut ctx = RowCtx {
        span: app.anchor_span(app.row),
        y: 0,
        max: 1,
    };
    // CV-8: 伸ばした行は高さの分の行を並べる(一番下の行は入る分だけ)。
    // cell-view.row-lines-height: 行の高さは、画面の外の列も含めた全部の列で決める。
    let tall = super::rows::height_cols(&lay);
    for (i, _, k) in super::rows::frame_in(app, &tall, data_h) {
        match &app.slots[i] {
            Slot::Row(r) => {
                ctx.y = lines.len();
                ctx.max = super::rows::height(app, &tall, i);
                lines.extend(data_row(app, &lay, &cols, i, &app.rows[*r], &ctx, k));
            }
            Slot::Head(g) => lines.push(heading_row(app, &lay, &cols, i, *g, w)),
            // SR-30: 見出しの上の空き。navigation.parent-child-away-mark: 別のまとまりにある親を添えた薄い行。
            Slot::Gap => lines.push(match app.ghost_at(i) {
                Some(g) => ghost_row(app, &lay, g, w),
                // navigation.group-separator: 横線の区切り。
                None if super::look::groups(app) == mdgrid::style::Groups::Rule => Line::from(
                    Span::styled(super::look::rule_char(app).repeat(w), faint_of(app)),
                ),
                None => Line::from(" ".repeat(w)),
            }),
        }
    }
    if app.slots.is_empty() {
        if let Some(e) = &app.view_error {
            let mut rest = sanitize(&Msg::ViewCannotOpen.fill(&[&e]));
            while !rest.is_empty() && lines.len() < h.saturating_sub(2) {
                let mut head = take(&rest, w);
                if head.is_empty() {
                    // 幅に1文字も入らない(狭すぎる)ときも1つずつ進める。
                    head = rest.graphemes(true).next().unwrap_or_default().to_string();
                }
                rest.drain(..head.len());
                lines.push(Line::from(fit(&head, w, Align::Left)));
            }
        } else {
            let note = if app.progress.done {
                Msg::NoNotes.text()
            } else {
                Msg::TableLoading.text()
            };
            lines.push(Line::from(fit(note, w, Align::Left)));
        }
    }
    // BV-14: 集計の行は表の下の端(下の帯の上)。集計の無いビューでは出さない。
    // stack.*: 縦に並べた表の区画は、下の帯とメッセージ行を持たない(画面に1つずつ。stack.rs)。
    let tail = if super::stack::in_region(app) {
        0
    } else {
        TAIL
    };
    let body = h.saturating_sub(tail + summary_rows(app));
    while lines.len() < body {
        lines.push(Line::from(" ".repeat(w)));
    }
    lines.truncate(body);
    if summary_rows(app) > 0 && lines.len() + tail < h {
        lines.push(summary_row(app, &lay, &cols));
    }
    // CE-25: 新しいノートの欄は表の下の端に(カレンダーとリストの選択の窓はこの上に重なる)。
    super::new_note::overlay(app, &mut lines, w);
    // CE-3: 候補のリストは入力ボックスの下(入らなければ上)に重ねる。
    super::list::overlay(app, &mut lines, w);
    // CE-20: 日付のカレンダーも入力ボックスの下(入らなければ上)に重ねる。
    super::calendar::overlay(app, &mut lines, w);
    super::builder::overlay(app, &mut lines, w);
    // cell-edit.date-words-preview: 日付の言葉の読みは入力の欄の横に重ねる(date_words.rs)。
    super::date_words::overlay(app, &mut lines, w);
    // CE-16: リストの選択の窓はセルの下(入らなければ上)に重ねる。
    super::listpick::overlay(app, &mut lines, w);
    // SR-24: その場の操作の一覧の窓もセルの下(入らなければ上)に重ねる。
    super::menu::overlay(app, &mut lines, w);
    // NV-9: 列の値の頻度表の窓も同じ形で重ねる(freq.rs)。
    super::freq::overlay(app, &mut lines, w);
    // NV-24: 並べ替えの窓は検索の欄の下、右の端に重ねる(sorts.rs)。
    super::sorts::overlay(app, &mut lines, w);
    // NV-29: 絞り込みの窓も検索の欄の下、右の端に重ねる(filters.rs)。
    super::filters::overlay(app, &mut lines, w);
    // WS-8: 表の一覧の引き出しは左の端、ヘッダーの下に重ねる(drawer.rs)。
    super::drawer::overlay(app, &mut lines, w);
    // REL-8: 画面の型のメニューはヘッダーのボタンのすぐ下に重ねる(screen_menu.rs)。
    super::screen_menu::overlay(app, &mut lines, w);
    // workspace.switch-open: お気に入りのワークスペースの切り替えの一覧。
    super::switch::overlay(app, &mut lines, w);
    super::key_notice::overlay(app, &mut lines, w);
    // CE-35: 列の型の窓は列の見出しのすぐ下に重ねる(type_menu.rs)。
    super::type_menu::overlay(app, &mut lines, w);
    if app.mode == Mode::Quit {
        quit_overlay(app, &mut lines, w);
    }
    if app.mode == Mode::Palette {
        super::help::palette_overlay(app, &mut lines, w);
    }
    if tail > 0 {
        lines.push(footer(app, w));
        lines.push(message(app, w));
    }
    lines.truncate(h);
    lines
}
