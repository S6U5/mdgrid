//! 表の行の高さと画面の位置(CV-8)。設定 `display.row_extra_lines` で、ノートの行を最大で「1 + その数」の
//! 行の高さまで伸ばす。行の高さは、ビューの全部の列(横に送って画面の外にある列も含む。cell-view.row-lines-height)の
//! セルとノートの欄の名前(cell-view.row-lines-note-name)のうち一番多くの行が要るものに合わせ、行ごとに変わる(見えている列だけで決めると、横に送ったとたんに縮む)。
//! まとまりの見出しと空き行は1行。`app.top` は slot の添字のまま(行の途中から描かない)。
//!
//! 行の位置を出す所(描く・クリック・入力の欄と窓・スクロール・ページ送り)は、ここの関数を通す。
//! 0 では、どの関数も今までの算術(1 slot = 画面の1行)をそのまま返す。

use super::app::App;
use super::cell::{cell_lines, shown};
use super::grid::Slot;
use super::view::visible_layout;

/// 行を伸ばす数(CV-8。ビューの設定の上書きを重ねた値)。
pub(crate) fn extra(app: &App) -> usize {
    usize::from(app.settings.display.over(&app.display).row_extra_lines)
}

/// cell-view.row-lines-columns: 列 `col`(ノートの欄は `file.name`)が、行を伸ばすときに折り返す列か。
/// `display.row_wrap` を書かなければ全部の列。
pub(crate) fn wraps(app: &App, col: &str) -> bool {
    app.settings
        .display
        .over(&app.display)
        .row_wrap
        .is_none_or(|w| w.has(col))
}

/// slot `i` の行の数(1〜1 + extra)。ノートの行だけが伸びる。
pub(crate) fn height(app: &App, cols: &[(usize, usize)], i: usize) -> usize {
    let n = extra(app);
    if n == 0 {
        return 1;
    }
    let Some(Slot::Row(r)) = app.slots.get(i) else {
        return 1;
    };
    let Some(row) = app.rows.get(*r) else {
        return 1;
    };
    cols.iter()
        .map(|&(j, cw)| {
            // cell-view.row-lines-note-name: ノートの欄の名前も、欄の幅で折り返した行の数を数える。
            if j == NOTE {
                return super::view::label_lines(app, row, cw, n + 1).len();
            }
            let col = &app.cols[j];
            cell_lines(app, &shown(app, row, col), row, col, cw, n + 1).len()
        })
        .max()
        .unwrap_or(1)
        .clamp(1, n + 1)
}

/// 見えている slot の (添字, 表の中の y, 描く行の数)。表の高さ `h` まで並べ、一番下の行は入る分だけ描く。
pub(crate) fn frame_in(app: &App, cols: &[(usize, usize)], h: usize) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    let mut y = 0;
    for i in app.top..app.slots.len() {
        if y >= h {
            break;
        }
        let k = height(app, cols, i).min(h - y);
        out.push((i, y, k));
        y += k;
    }
    out
}

/// 高さを決める列(全部の列と、その列の幅)と、見えている slot(`frame_in` の戻り)。
type Frame = (Vec<(usize, usize)>, Vec<(usize, usize, usize)>);

/// `height_cols` の中で、ノートの欄(名前)を指す列の添字(表の列の添字と重ならない値)。
const NOTE: usize = usize::MAX;

/// 行の高さを決める列: ビューの全部の列と、その列の幅(画面の外の列も、切って見せている右端の列も、列の幅で)。
/// 最後にノートの欄(`NOTE`)とその幅を足す(cell-view.row-lines-note-name)。
pub(crate) fn height_cols(lay: &super::view::Layout) -> Vec<(usize, usize)> {
    lay.widths
        .iter()
        .copied()
        .enumerate()
        .chain([(NOTE, lay.label_w)])
        .collect()
}

/// 今の画面の、見えている slot(`frame_in` を全部の列と表の高さで)。
fn frame(app: &App) -> Frame {
    let (lay, _) = visible_layout(app);
    let cols = height_cols(&lay);
    let f = frame_in(app, &cols, app.data_height());
    (cols, f)
}

/// slot `i` の1行目の、表の中の y。見えていなければ None。
pub(crate) fn slot_y(app: &App, i: usize) -> Option<usize> {
    if extra(app) == 0 {
        let h = app.data_height();
        return (i >= app.top && i < app.top + h).then(|| i - app.top);
    }
    let (_, f) = frame(app);
    f.iter().find(|&&(s, _, _)| s == i).map(|&(_, y, _)| y)
}

/// 表の中の y `dy` にある slot の添字(表の高さの中であることは呼ぶ側が確かめる)。行の無い所なら None
/// (0 では slot の数を超えた添字も返す。今までどおり呼ぶ側が数と比べる)。
pub(crate) fn slot_at(app: &App, dy: usize) -> Option<usize> {
    if extra(app) == 0 {
        return Some(app.top + dy);
    }
    let (_, f) = frame(app);
    f.iter()
        .find(|&&(_, y, k)| dy >= y && dy < y + k)
        .map(|&(i, _, _)| i)
}

/// ページ送り(PageUp・PageDown)で動く行の数: 画面に高さ全部が入っている slot の数(少なくとも1)。
/// 表の下の端より下は1行の slot が続くとして数える(0 では表の高さ)。
pub(crate) fn page(app: &App) -> usize {
    let h = app.data_height().max(1);
    if extra(app) == 0 {
        return h;
    }
    let (cols, f) = frame(app);
    let mut n = 0;
    let mut used = 0;
    for &(i, _, k) in &f {
        if k < height(app, &cols, i) {
            break;
        }
        n += 1;
        used += k;
    }
    if f.last().is_some_and(|&(i, _, _)| i + 1 >= app.slots.len()) {
        n += h.saturating_sub(used);
    }
    n.max(1)
}

/// 選んだ行(`app.row`)の高さ全部が見える `top`(SR-3 の縦の送り)。もう見えていれば今の `top`。
/// 画面より高い行は、その行を一番上に置く(上から入る分だけ見せる)。
pub(crate) fn top_for(app: &App) -> usize {
    if app.row < app.top {
        return app.row;
    }
    let (cols, f) = frame(app);
    let h = app.data_height().max(1);
    if f.iter()
        .any(|&(i, _, k)| i == app.row && k == height(app, &cols, i))
    {
        return app.top;
    }
    let mut t = app.row;
    let mut used = height(app, &cols, t);
    while t > 0 {
        let up = height(app, &cols, t - 1);
        if used + up > h {
            break;
        }
        t -= 1;
        used += up;
    }
    t
}
