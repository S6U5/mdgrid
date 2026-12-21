//! 画面(実行ファイルの側)。形は docs/design.md の「画面の形」。
//! ライブラリ(核)は ratatui に依存しない。核には Source と Changes だけで触れる(SC-14)。

pub mod app;
pub mod bands;
pub mod builder;
pub mod calendar;
mod cands;
pub mod cell;
pub(crate) mod children;
pub(crate) mod chips;
pub mod columns;
pub(crate) mod conds;
mod date_words;
pub mod detail;
pub(crate) mod notices;
pub(crate) mod notify;
// routine.*: ルーチンの回を作る。
pub(crate) mod ai_ask;
pub(crate) mod proposals;
pub(crate) mod routine;
// navigation.across-*: ワークスペースを横断して探す。
pub(crate) mod across;
// 差分は --apply と共有するので src/diff.rs にある(今までの道 `ui::diff` はそのまま使える)。
pub(crate) use crate::diff;
pub mod add_row;
pub mod chart;
pub mod display;
pub mod drawer;
pub mod editor_open;
pub mod entry;
pub mod export;
pub mod external;
pub mod filters;
pub mod folder_tree;
pub mod freq;
pub mod gantt;
mod gitflow;
pub(crate) mod glyphs;
pub mod grid;
pub mod help;
pub mod hyperlink;
pub mod input;
pub mod kanban;
pub mod keep;
pub(crate) mod key_ledger;
pub(crate) mod key_notice;
pub mod keymap;
pub mod list;
pub mod listpick;
pub mod look;
pub mod look_section;
pub mod menu;
pub mod native_io;
pub mod native_views;
pub mod nav;
pub mod new_note;
pub mod note_rename;
pub mod note_trash;
pub mod places;
pub mod popup;
pub(crate) mod profile;
pub(crate) mod regex_replace;
pub mod relations;
pub mod relmap;
pub mod review;
pub(crate) mod rows;
mod rule_rewrite;
pub mod screen_menu;
pub(crate) mod screens;
pub(crate) mod sessions;
pub mod settings;
pub mod settings_nav;
pub mod settings_pick;
pub mod settings_view;
pub mod sorts;
pub mod stack;
pub mod starter;
pub mod startup;
pub mod switch;
pub mod termbg;
pub mod theme;
mod then;
pub mod type_menu;
pub mod view;
pub mod view_tabs;
pub mod vim;
pub mod width;
pub mod workspace;

pub use app::{dumb_terminal, App, ColorMode};

use ratatui::buffer::{Buffer, CellDiffOption};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::num::NonZeroU16;
use unicode_segmentation::UnicodeSegmentation;

/// 描く範囲(最下行と右端の1桁を空けたもの)。
fn draw_area(frame: &Frame<'_>) -> Rect {
    screen_area(frame.area())
}

/// 画面の全体 `full` のうちの描く範囲。
pub fn screen_area(full: Rect) -> Rect {
    Rect {
        x: full.x,
        y: full.y,
        width: full.width.saturating_sub(1),
        height: full.height.saturating_sub(1),
    }
}

/// 画面を描く。最下行と右端の1桁は空ける(端末の自動折り返しを避ける)。
pub fn draw(frame: &mut Frame<'_>, app: &App) {
    let area = draw_area(frame);
    app.url_spots.clear();
    let lines = view::render(app, area.width as usize, area.height as usize);
    paint(frame, app, lines, view::cursor(app));
}

/// 画面を描く(画面を回す側から)。縦に並べた表(stack.*)は、ほかの表をためた変更に合わせて組み直してから、
/// 区画を上から並べて描く。並べていなければ `draw` と同じ。
pub fn draw_screen(frame: &mut Frame<'_>, app: &mut App) {
    if app.stack.is_none() || !stack::in_region(app) {
        return draw(frame, app);
    }
    app.stack_sync();
    let area = draw_area(frame);
    app.url_spots.clear();
    let (lines, cursor) = stack::render(app, area.width as usize, area.height as usize);
    paint(frame, app, lines, cursor);
}

/// 描いた行を画面に置き、テーマで塗り、入力のカーソルを置く。
fn paint(
    frame: &mut Frame<'_>,
    app: &App,
    mut lines: Vec<Line<'static>>,
    cursor: Option<(u16, u16)>,
) {
    let full = frame.area();
    let area = draw_area(frame);
    // screen.window-chip-remnants: 重ねた窓に体を隠された札の丸い端の字を空白にする(どの窓でも)。
    for line in &mut lines {
        chips::drop_lone_caps(line);
    }
    // SR-10: `TERM=dumb` では絵文字を出さない(同じ幅の `?` と空白に置き換えるので、桁はずれない)。
    if app.no_emoji {
        for line in &mut lines {
            for span in &mut line.spans {
                if width::has_emoji(&span.content) {
                    span.content = width::replace_emoji(&span.content).into();
                }
            }
        }
    }
    // SR-33: モダンな見た目では、画面ごとに残っている反転(ビューの設定・ヘルプのパレットなど)も、
    // 選びの背景の色にそろえる。classic と色なしでは反転のまま。
    if let Some(l) = look::look(app) {
        for line in &mut lines {
            line.style = l.swap_reverse(line.style);
            for span in &mut line.spans {
                span.style = l.swap_reverse(span.style);
            }
        }
    }
    let lines_bg: Vec<Option<ratatui::style::Color>> = lines.iter().map(|l| l.style.bg).collect();
    if app.ambiguous_wide {
        write_lines(frame.buffer_mut(), area, &lines);
    } else {
        frame.render_widget(Paragraph::new(lines), area);
    }
    // NV-23・SR-1: 帯の地の色を敷いた行(ビューの帯・ヘッダーと半行の余白)は、描かない右端の1桁も同じに塗る
    // (帯が画面の右の端まで続いて見えるように。テーマの塗り替えより先)。
    if let Some(band) = look::bar_bg(app) {
        let edge = full.right().saturating_sub(1);
        let last = full.bottom().saturating_sub(1);
        if edge > area.x && edge >= area.right() {
            let buf = frame.buffer_mut();
            for (dy, line) in lines_bg.iter().enumerate() {
                let y = area.y + dy as u16;
                if y >= last || *line != Some(band) {
                    continue;
                }
                // 半行の余白の行は同じ字(画面の地の色の半分の塗り)、ほかは帯の地の色の空白。
                let src = buf[(edge - 1, y)].clone();
                if matches!(src.symbol(), "▀" | "▄") {
                    buf[(edge, y)] = src;
                } else {
                    buf[(edge, y)].reset();
                    buf[(edge, y)].set_bg(band);
                }
            }
        }
    }
    // SR-26・SR-27: テーマは描き終えたバッファを役割で塗り替える(色なし・default では何もしない)。
    theme::paint(frame.buffer_mut(), full, app);
    // SR-17: 入力ボックスでは端末のカーソルを入力の位置に置く(IME の変換の窓がそこに出る)。
    // 置かなければ ratatui がカーソルを隠す。
    if let Some((x, y)) = cursor {
        if x < area.width && y < area.height {
            frame.set_cursor_position((area.x + x, area.y + y));
        }
    }
}

/// East Asian Ambiguous を幅2で数えるとき(CV-6)の描画。ratatui はそれを幅1と数えるので、
/// 書記素ごとに width.rs の幅でセルに置き、幅を ratatui より広く数えた書記素には `ForcedWidth` を付けて、
/// 後ろのセルを書かない(端末が2桁に描く分を空ける)。行は view が幅に合わせて作ってある。
fn write_lines(buf: &mut Buffer, area: Rect, lines: &[Line<'static>]) {
    for (dy, line) in lines.iter().enumerate().take(area.height as usize) {
        let y = area.y + dy as u16;
        let mut x = 0usize;
        'line: for span in &line.spans {
            let style = line.style.patch(span.style);
            for g in span.content.graphemes(true) {
                let gw = width::grapheme_width(g);
                if gw == 0 {
                    continue;
                }
                if x + gw > area.width as usize {
                    break 'line;
                }
                let cx = area.x + x as u16;
                let cell = &mut buf[(cx, y)];
                cell.set_symbol(g).set_style(style);
                if gw > width::narrow_width(g) {
                    if let Some(n) = NonZeroU16::new(gw as u16) {
                        cell.set_diff_option(CellDiffOption::ForcedWidth(n));
                    }
                }
                for k in 1..gw {
                    buf[(cx + k as u16, y)].reset();
                }
                x += gw;
            }
        }
    }
}

#[cfg(test)]
mod test_across;
#[cfg(test)]
mod test_action_menu;
#[cfg(test)]
mod test_action_menu_gaps;
#[cfg(test)]
mod test_action_menu_more;
#[cfg(test)]
mod test_add_column;
#[cfg(all(test, unix))]
mod test_ai_ask;
#[cfg(test)]
mod test_audit4;
#[cfg(test)]
mod test_bom_values;
#[cfg(test)]
mod test_borders;
#[cfg(test)]
mod test_bulk_outside;
#[cfg(test)]
mod test_calendar;
#[cfg(test)]
mod test_calendar_seconds;
#[cfg(test)]
mod test_candidate_order;
#[cfg(test)]
mod test_cell_marks;
#[cfg(test)]
mod test_chart;
#[cfg(test)]
mod test_chart2;
#[cfg(test)]
mod test_chart3;
#[cfg(test)]
mod test_chart_fix;
#[cfg(test)]
mod test_chart_fix2;
#[cfg(test)]
mod test_chart_fix3;
#[cfg(test)]
mod test_chart_fix4;
#[cfg(test)]
mod test_checkbox;
#[cfg(test)]
mod test_checkbox_two_state;
#[cfg(test)]
mod test_children;
#[cfg(test)]
mod test_clear_input;
#[cfg(test)]
mod test_click_name;
#[cfg(test)]
mod test_colors_more;
#[cfg(test)]
mod test_colors_screen;
#[cfg(test)]
mod test_column_types;
#[cfg(test)]
mod test_column_types_more;
#[cfg(test)]
mod test_column_width_config;
#[cfg(test)]
mod test_date_words;
#[cfg(test)]
mod test_datetime_offsets;
#[cfg(test)]
mod test_declared_columns;
#[cfg(test)]
mod test_default_view;
#[cfg(test)]
mod test_detail;
#[cfg(test)]
mod test_detail_body;
#[cfg(test)]
mod test_detail_look;
#[cfg(test)]
mod test_display_more;
#[cfg(test)]
mod test_display_name_everywhere;
#[cfg(test)]
mod test_display_options;
#[cfg(test)]
mod test_edit_design;
#[cfg(test)]
mod test_export;
#[cfg(test)]
mod test_export_infolder;
#[cfg(test)]
mod test_external;
#[cfg(test)]
mod test_filter_stack;
#[cfg(test)]
mod test_filter_window;
#[cfg(test)]
// 錠のある試験のファイルの use を書き換えないため(specs/_history/decidespec/_changes/2026-10-14-fmt-view-bar-cases.md)。
#[allow(unused_imports)]
mod test_filter_window_more;
#[cfg(test)]
mod test_folder_tree;
#[cfg(test)]
mod test_freq_chips;
#[cfg(test)]
mod test_gantt;
#[cfg(test)]
mod test_gantt_axis;
#[cfg(test)]
mod test_gantt_axis_fix;
#[cfg(test)]
mod test_gantt_axis_more;
#[cfg(test)]
mod test_gantt_axis_sel;
#[cfg(test)]
mod test_gantt_controls;
#[cfg(test)]
mod test_gantt_more;
#[cfg(test)]
mod test_gitflow;
#[cfg(test)]
mod test_group_gap;
#[cfg(test)]
mod test_group_heading;
#[cfg(test)]
mod test_group_separator;
#[cfg(test)]
mod test_group_values;
#[cfg(test)]
mod test_half_explicit_rounds_up;
#[cfg(test)]
mod test_header_buttons;
#[cfg(test)]
mod test_header_lines;
#[cfg(test)]
mod test_kanban;
#[cfg(test)]
mod test_kanban_cards;
#[cfg(test)]
mod test_kanban_fix;
#[cfg(test)]
mod test_kanban_fix2;
#[cfg(test)]
mod test_kanban_fix3;
#[cfg(test)]
mod test_kanban_fix4;
#[cfg(test)]
mod test_kanban_fix5;
#[cfg(test)]
mod test_kanban_fix6;
#[cfg(test)]
mod test_key_ops;
#[cfg(test)]
mod test_keyboard;
#[cfg(test)]
mod test_ledger_fixes;
#[cfg(test)]
mod test_linked_note;
#[cfg(test)]
mod test_list_chips;
#[cfg(test)]
mod test_list_narrow;
#[cfg(test)]
mod test_load_throttle;
#[cfg(test)]
mod test_look;
#[cfg(test)]
mod test_lookup_shown;
#[cfg(test)]
mod test_modern_rest;
#[cfg(test)]
mod test_mouse_keys;
#[cfg(test)]
mod test_new_child;
#[cfg(test)]
mod test_new_note_rule_values;
#[cfg(test)]
mod test_note_bodies;
#[cfg(test)]
mod test_note_body_outside;
#[cfg(test)]
mod test_note_editor;
#[cfg(test)]
mod test_note_form;
#[cfg(test)]
mod test_note_form_back;
#[cfg(test)]
mod test_note_form_mouse;
#[cfg(test)]
mod test_note_form_place;
#[cfg(test)]
mod test_note_form_same;
#[cfg(test)]
mod test_note_time;
#[cfg(test)]
mod test_padding_default_one;
#[cfg(test)]
mod test_parent_link_input;
#[cfg(test)]
mod test_paste;
#[cfg(test)]
mod test_places;
#[cfg(test)]
mod test_places_align;
#[cfg(test)]
mod test_places_more;
#[cfg(test)]
mod test_problems;
#[cfg(test)]
mod test_proposals;
#[cfg(test)]
mod test_read_only_reason;
#[cfg(test)]
mod test_recent;
#[cfg(test)]
mod test_recurrence_type;
#[cfg(test)]
mod test_regex_replace;
#[cfg(test)]
mod test_relations;
#[cfg(test)]
mod test_relations_open;
#[cfg(test)]
mod test_relmap;
#[cfg(test)]
mod test_relmap_click;
#[cfg(test)]
mod test_relmap_er;
#[cfg(test)]
mod test_relmap_names;
#[cfg(test)]
mod test_relmap_new_note;
#[cfg(test)]
mod test_relmap_new_note_load;
#[cfg(test)]
mod test_relmap_new_row;
#[cfg(test)]
mod test_relmap_scroll;
#[cfg(test)]
mod test_review6;
#[cfg(test)]
mod test_rich_cells;
#[cfg(test)]
mod test_rich_cells_first;
#[cfg(test)]
mod test_rich_cells_fit;
#[cfg(test)]
mod test_rich_cells_more;
#[cfg(test)]
mod test_row_lines;
#[cfg(test)]
mod test_row_lines_more;
#[cfg(test)]
mod test_rule_builder;
#[cfg(test)]
mod test_screen_tabs_fixed;
#[cfg(test)]
mod test_selects_cache;
#[cfg(test)]
mod test_sort_more;
#[cfg(test)]
mod test_sort_remove;
#[cfg(test)]
mod test_sort_window;
#[cfg(test)]
mod test_style_frames;
#[cfg(test)]
mod test_style_list_pill;
#[cfg(test)]
mod test_style_overlay;
#[cfg(test)]
mod test_style_props;
#[cfg(test)]
mod test_style_screen;
#[cfg(test)]
mod test_style_selected;
#[cfg(test)]
mod test_tab_break;
#[cfg(test)]
mod test_tab_wrap;
#[cfg(test)]
mod test_tab_wrap_below;
#[cfg(test)]
mod test_table_names;
#[cfg(test)]
mod test_table_sort;
#[cfg(test)]
mod test_theme_meaning;
#[cfg(test)]
mod test_then;
#[cfg(test)]
mod test_time_picker;
#[cfg(test)]
mod test_trust_notices;
#[cfg(test)]
mod test_url_click;
#[cfg(test)]
mod test_url_links;
#[cfg(test)]
mod test_value_labels_cells;
#[cfg(test)]
mod test_value_labels_list;
#[cfg(test)]
mod test_view_tabs_auto;
#[cfg(test)]
mod test_workspace;
#[cfg(test)]
mod test_ws_drawer;
#[cfg(test)]
mod test_ws_drawer_more;
// 受け入れの試験(書き換えない)の書き方に当たる clippy の指摘は、ここで許す。
#[cfg(test)]
mod test_bar_padding;
#[cfg(test)]
mod test_bar_padding_half;
#[cfg(test)]
mod test_bar_padding_theme;
#[cfg(test)]
mod test_conditions;
#[cfg(test)]
mod test_crumb_button;
#[cfg(test)]
mod test_csv_note_only;
#[cfg(test)]
mod test_csv_note_only_more;
#[cfg(test)]
mod test_csv_source;
#[cfg(test)]
mod test_csv_usable;
#[cfg(test)]
mod test_editor_open;
#[cfg(test)]
mod test_empty_screens;
#[cfg(test)]
#[allow(clippy::manual_contains, clippy::cloned_ref_to_slice_refs)]
mod test_freq;
#[cfg(test)]
mod test_freq_more;
#[cfg(test)]
mod test_gaps;
#[cfg(test)]
mod test_grid;
#[cfg(test)]
mod test_half_row_inverse;
#[cfg(test)]
mod test_half_row_inverse_termbg;
#[cfg(test)]
mod test_header_menu;
#[cfg(test)]
mod test_help;
#[cfg(test)]
mod test_help_markers;
#[cfg(test)]
mod test_help_run;
#[cfg(test)]
mod test_hwheel;
#[cfg(test)]
mod test_input;
#[cfg(test)]
mod test_keep;
#[cfg(test)]
mod test_keys_doc;
#[cfg(test)]
mod test_language;
#[cfg(test)]
mod test_language_more;
#[cfg(test)]
mod test_layout_util;
#[cfg(test)]
mod test_ledger_conditions;
#[cfg(test)]
mod test_link_labels;
#[cfg(test)]
mod test_link_settings;
#[cfg(test)]
mod test_list_type;
#[cfg(test)]
mod test_look_custom;
#[cfg(test)]
mod test_look_keep;
#[cfg(test)]
mod test_look_scope;
#[cfg(test)]
mod test_look_section;
#[cfg(test)]
mod test_native_state;
#[cfg(test)]
mod test_native_views;
#[cfg(test)]
mod test_nav;
#[cfg(test)]
mod test_nerd_icons;
#[cfg(test)]
mod test_new_button_header;
#[cfg(test)]
mod test_new_note;
#[cfg(test)]
mod test_new_note_folders;
#[cfg(test)]
mod test_new_note_gaps;
#[cfg(test)]
mod test_new_note_infolder;
#[cfg(test)]
mod test_new_note_more;
#[cfg(test)]
mod test_new_note_order;
#[cfg(test)]
mod test_note_column;
#[cfg(test)]
mod test_note_name;
#[cfg(test)]
mod test_note_name_everywhere;
#[cfg(test)]
mod test_note_path;
#[cfg(test)]
mod test_note_rename;
#[cfg(test)]
mod test_note_trash;
#[cfg(test)]
mod test_notices;
#[cfg(test)]
mod test_notify;
#[cfg(test)]
mod test_number_format;
#[cfg(test)]
mod test_open_url_key;
#[cfg(test)]
mod test_pending_shape;
#[cfg(test)]
mod test_plural_en;
#[cfg(test)]
mod test_routine;
#[cfg(test)]
mod test_screen;
#[cfg(test)]
mod test_search_bar;
#[cfg(test)]
mod test_search_box;
#[cfg(test)]
mod test_search_not_found;
#[cfg(test)]
mod test_search_scope;
#[cfg(test)]
mod test_sessions;
#[cfg(test)]
mod test_settings_apply_key;
#[cfg(test)]
mod test_settings_close;
#[cfg(test)]
mod test_settings_head;
#[cfg(test)]
mod test_settings_screen;
#[cfg(test)]
mod test_settings_sections;
#[cfg(test)]
mod test_shift_arrows;
#[cfg(test)]
mod test_stack;
#[cfg(test)]
mod test_starter;
#[cfg(test)]
mod test_starter_more;
#[cfg(test)]
mod test_startup;
#[cfg(test)]
mod test_state_order;
#[cfg(test)]
mod test_summaries;
#[cfg(test)]
mod test_switch;
#[cfg(test)]
mod test_themes;
#[cfg(test)]
mod test_themes_more;
#[cfg(test)]
mod test_tree;
#[cfg(test)]
mod test_tree_held;
#[cfg(test)]
mod test_type_replaces_more;
#[cfg(test)]
mod test_untyped_date;
#[cfg(test)]
mod test_unwritable;
#[cfg(test)]
mod test_view_bar;
#[cfg(test)]
mod test_view_bar_cases;
#[cfg(test)]
mod test_view_bar_plain;
#[cfg(test)]
mod test_view_delete_undo;
#[cfg(test)]
mod test_view_tabs;
#[cfg(test)]
mod test_vim;
#[cfg(test)]
mod test_wbs;
