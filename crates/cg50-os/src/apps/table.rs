use sh7305_core::KeyId;

use crate::display::*;
use crate::math::ops::val_as_real;
use crate::math::{eval_readonly, eval_with_x, exact_real_math, format_f64, DisplayFormat};
use crate::os::app_states::{GraphView, TableView};
use crate::os::frac_edit::{F_BAR, F_CLOSE, F_OPEN, F_WHOLE};
use crate::os::key_input::key_to_token;
use crate::os::state::ScreenMode;
use crate::os::Cg50Os;

const VISIBLE_ROWS: usize = 5;
const MAX_TABLE_ROWS: usize = 2001;
const ROW_DIV_ACTIVE: Rgba = [56, 98, 176, 255];
const MUTED_ON_DARK: Rgba = [156, 184, 232, 255];

fn safe_step(step: f64) -> f64 {
    if step.is_finite() && step.abs() >= 1e-6 { step.abs() } else { 1.0 }
}

fn table_row_count(start: f64, end: f64, step: f64) -> usize {
    let s = safe_step(step);
    let span = (end - start).abs();
    if !span.is_finite() { return 1; }
    let n = (span / s + 1e-9).floor();
    if !n.is_finite() || n < 0.0 { return 1; }
    ((n as usize).saturating_add(1)).clamp(1, MAX_TABLE_ROWS)
}

fn table_x(start: f64, end: f64, step: f64, idx: usize) -> f64 {
    let s = safe_step(step);
    let dir = if end >= start { 1.0 } else { -1.0 };
    let raw = start + dir * (idx as f64) * s;
    if raw.abs() < s * 1e-9 || raw.abs() < 1e-13 { 0.0 } else { raw }
}

fn parse_setting_val(s: &str, ctx: &crate::math::EvalContext) -> Option<f64> {
    let trimmed = s.trim();
    if trimmed.is_empty() { return None; }
    if let Ok(v) = trimmed.parse::<f64>() {
        if v.is_finite() { return Some(v); }
    }
    if let Ok(val) = eval_readonly(trimmed, ctx) {
        if let Ok(v) = val_as_real(&val) {
            if v.is_finite() { return Some(v); }
        }
    }
    None
}

fn is_setting_token(tok: &str) -> bool {
    !tok.is_empty()
        && !matches!(tok, "→" | "," | "=" | "{" | "}" | "[" | "]" | "\"" | " " | "List " | "Mat " | "X")
}

fn current_setting_value(os: &Cg50Os) -> f64 {
    match os.table.set_row {
        0 => os.table.start,
        1 => os.table.end,
        _ => os.table.step,
    }
}

fn commit_setting_edit(os: &mut Cg50Os) {
    if let Some(v) = parse_setting_val(&os.table.edit.buf, &os.ctx) {
        let mut changed = false;
        match os.table.set_row {
            0 => {
                if (os.table.start - v).abs() > 1e-15 {
                    os.table.start = v;
                    changed = true;
                }
            }
            1 => {
                if (os.table.end - v).abs() > 1e-15 {
                    os.table.end = v;
                    changed = true;
                }
            }
            _ => {
                if v.abs() >= 1e-6 {
                    let s = v.abs();
                    if (os.table.step - s).abs() > 1e-15 {
                        os.table.step = s;
                        changed = true;
                    }
                }
            }
        }
        if changed {
            os.table.scroll = 0;
        }
    }
    let count = table_row_count(os.table.start, os.table.end, os.table.step);
    os.table.scroll = os.table.scroll.min(count - 1);
}

fn begin_setting_edit_from_current(os: &mut Cg50Os) {
    let txt = format_f64(current_setting_value(os), os.setup.display_fmt);
    os.table.edit.set(&txt);
    os.table.editing = true;
}

fn switch_to_graph_plot(os: &mut Cg50Os) {
    let any_active = (0..6).any(|i| os.graph.active[i] && !os.ctx.y_funcs[i].trim().is_empty());
    if !any_active {
        for i in 0..3 {
            if !os.ctx.y_funcs[i].trim().is_empty() {
                os.graph.active[i] = true;
            }
        }
    }
    os.graph.tangent_x = None;
    os.graph.integral_range = None;
    os.graph.view = GraphView::Plot;
    os.mode = ScreenMode::App(AppId::Graph);
}

pub fn handle_table_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.table.view == TableView::Set {
        handle_set_key(os, key, shift, alpha);
        return;
    }

    let row_count = table_row_count(os.table.start, os.table.end, os.table.step);
    os.table.scroll = os.table.scroll.min(row_count - 1);

    match key {
        KeyId::Up => {
            let delta = if shift { VISIBLE_ROWS } else { 1 };
            os.table.scroll = os.table.scroll.saturating_sub(delta);
        }
        KeyId::Down | KeyId::Exe => {
            let delta = if shift && key == KeyId::Down { VISIBLE_ROWS } else { 1 };
            os.table.scroll = (os.table.scroll + delta).min(row_count - 1);
        }
        KeyId::F1 => {
            os.graph.editing = false;
            os.graph.view = GraphView::FuncList;
            os.mode = ScreenMode::App(AppId::Graph);
        }
        KeyId::F5 => {
            os.table.view = TableView::Set;
            os.table.editing = false;
            os.table.set_row = os.table.set_row.min(2);
        }
        KeyId::F6 => switch_to_graph_plot(os),
        _ => {}
    }
}

fn handle_set_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    os.table.set_row = os.table.set_row.min(2);
    if os.table.editing {
        match key {
            KeyId::Exit => os.table.editing = false,
            KeyId::Left => os.table.edit.move_left(),
            KeyId::Right => os.table.edit.move_right(),
            KeyId::Del => os.table.edit.backspace(),
            KeyId::AcOn | KeyId::F5 => os.table.edit.clear(),
            KeyId::Exe | KeyId::Down => {
                commit_setting_edit(os);
                os.table.editing = false;
                os.table.set_row = (os.table.set_row + 1) % 3;
            }
            KeyId::Up => {
                commit_setting_edit(os);
                os.table.editing = false;
                os.table.set_row = (os.table.set_row + 2) % 3;
            }
            KeyId::F6 => {
                commit_setting_edit(os);
                os.table.editing = false;
                os.table.view = TableView::Sheet;
            }
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    if is_setting_token(tok) {
                        os.table.edit.insert_str(tok);
                    }
                }
            }
        }
        return;
    }

    match key {
        KeyId::Up => os.table.set_row = (os.table.set_row + 2) % 3,
        KeyId::Down => os.table.set_row = (os.table.set_row + 1) % 3,
        KeyId::F1 | KeyId::Right => begin_setting_edit_from_current(os),
        KeyId::Left => {
            begin_setting_edit_from_current(os);
            os.table.edit.move_left();
        }
        KeyId::Del | KeyId::AcOn => {
            os.table.edit.clear();
            os.table.editing = true;
        }
        KeyId::F5 => {
            os.table.start = -3.0;
            os.table.end = 5.0;
            os.table.step = 1.0;
            os.table.scroll = 0;
        }
        KeyId::Exit | KeyId::F6 | KeyId::Exe => {
            let count = table_row_count(os.table.start, os.table.end, os.table.step);
            os.table.scroll = os.table.scroll.min(count - 1);
            os.table.view = TableView::Sheet;
        }
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                if is_setting_token(tok) {
                    os.table.edit.set(tok);
                    os.table.editing = true;
                }
            }
        }
    }
}

fn format_table_cell(v: f64, fmt: DisplayFormat, max_chars: usize) -> String {
    if !v.is_finite() { return "ERROR".into(); }
    let s = format_f64(v, fmt);
    if s.chars().count() <= max_chars {
        return s;
    }
    let vc = if v.abs() < 1e-13 { 0.0 } else { v };
    if vc != 0.0 && vc.abs() >= 1e-3 && vc.abs() < 1e7 {
        for prec in (0..=6).rev() {
            let cand = format!("{:.*}", prec, vc);
            let trimmed = if cand.contains('.') {
                cand.trim_end_matches('0').trim_end_matches('.')
            } else {
                cand.as_str()
            };
            let trimmed = if trimmed == "-0" { "0" } else { trimmed };
            if trimmed.chars().count() <= max_chars {
                return trimmed.into();
            }
        }
    }
    for prec in (0..=4).rev() {
        let raw = format!("{:.*e}", prec, vc);
        if let Some((m, e)) = raw.split_once('e') {
            let m = m.trim_end_matches('0').trim_end_matches('.');
            let cand = format!("{m}E{e}");
            if cand.chars().count() <= max_chars {
                return cand;
            }
        }
    }
    s.chars().take(max_chars).collect()
}

fn find_frac_bounds(chars: &[char], o: usize) -> Option<(Option<usize>, usize, usize)> {
    let (mut w, mut bar) = (None, None);
    for (j, &ch) in chars.iter().enumerate().skip(o + 1) {
        if ch == F_WHOLE && w.is_none() { w = Some(j); }
        else if ch == F_BAR && bar.is_none() { bar = Some(j); }
        else if ch == F_CLOSE { return Some((w, bar?, j)); }
    }
    None
}

fn measure_math_expr(expr: &str, main_scale: i32) -> i32 {
    let chars: Vec<char> = expr.chars().collect();
    let (mut x, mut i) = (0i32, 0usize);
    while i < chars.len() {
        if chars[i] == F_OPEN {
            if let Some((w_opt, bar, close)) = find_frac_bounds(&chars, i) {
                if let Some(wi) = w_opt {
                    x += ((wi - (i + 1)) as i32 * 7).max(9) + 3;
                }
                let ns = w_opt.map(|wi| wi + 1).unwrap_or(i + 1);
                let nw = ((bar - ns) as i32 * 7).max(9);
                let dw = ((close - (bar + 1)) as i32 * 7).max(9);
                x += nw.max(dw) + 8;
                i = close + 1;
                continue;
            }
        }
        x += 7 * main_scale;
        i += 1;
    }
    x
}

fn draw_bounded_value_right(
    c: &mut Canvas,
    right_x: i32,
    cy: i32,
    max_w: i32,
    val: f64,
    fmt: DisplayFormat,
    math_io: bool,
    mixed_frac: bool,
    color: Rgba,
) -> (i32, bool) {
    let dec = format_f64(val, fmt);
    if math_io {
        if let Some(math_s) = exact_real_math(val, mixed_frac) {
            let w2 = measure_math_expr(&math_s, 2);
            if w2 <= max_w {
                draw_math_right(c, right_x, cy, &math_s, 2, color);
                return (w2, math_s != dec);
            }
            let w1 = measure_math_expr(&math_s, 1);
            if w1 <= max_w {
                draw_math_right(c, right_x, cy, &math_s, 1, color);
                return (w1, math_s != dec);
            }
        }
    }
    let w2 = Canvas::measure_text(&dec, 2);
    if w2 <= max_w {
        c.draw_text_right(right_x, cy - 8, &dec, color, 2);
        return (w2, false);
    }
    let max_chars = (max_w / 7).max(4) as usize;
    let fitted = format_table_cell(val, fmt, max_chars);
    let w1 = Canvas::measure_text(&fitted, 1);
    c.draw_text_right(right_x, cy - 4, &fitted, color, 1);
    (w1, false)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if max_chars <= 2 {
        return s.chars().take(max_chars).collect();
    }
    let mut out: String = s.chars().take(max_chars - 2).collect();
    out.push_str("..");
    out
}

pub fn render_table(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    if os.table.view == TableView::Set {
        render_table_setting(os, c);
    } else {
        render_table_sheet(os, c);
    }
}

fn render_table_setting(os: &Cg50Os, c: &mut Canvas) {
    let row_count = table_row_count(os.table.start, os.table.end, os.table.step);

    // Header bar
    c.fill_vgradient(0, BODY_Y, 384, 20, STATUS_TOP, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(12, BODY_Y + 6, "Table Setting", CASIO_BLUE_DARK, 1);
    let count_lbl = if row_count == 1 { "1 row".to_string() } else { format!("{row_count} rows") };
    c.draw_text_right(372, BODY_Y + 6, &count_lbl, INK_MUTED, 1);

    // Bordered colon-aligned Start / End / Step table
    let (card_x, card_y, card_w, row_h) = (10, BODY_Y + 28, 364, 28);
    let rows = [("Start", os.table.start), ("End", os.table.end), ("Step", os.table.step)];
    c.stroke_rect(card_x, card_y, card_w, row_h * 3 + 1, SOFTKEY_BORDER);

    for (i, (label, val)) in rows.iter().enumerate() {
        let ry = card_y + 1 + (i as i32) * row_h;
        let sel = i == os.table.set_row.min(2);
        let bg = if sel { CASIO_BLUE_DARK } else if i % 2 == 1 { ROW_ALT } else { WHITE };
        c.fill_rect(card_x + 1, ry, card_w - 2, row_h - 1, bg);
        if i < 2 {
            c.fill_rect(card_x + 1, ry + row_h - 1, card_w - 2, 1, GRID_LIGHT);
        }

        let fg_label = if sel { WHITE } else { BLACK };
        let fg_colon = if sel { WHITE } else { INK_MUTED };
        c.draw_text(card_x + 12, ry + 10, label, fg_label, 1);
        c.draw_text(card_x + 86, ry + 10, ":", fg_colon, 1);

        if sel && os.table.editing {
            render_setting_edit_box(c, card_x + 97, ry + 4, card_w - 105, 19, &os.table.edit);
        } else {
            let txt = format_f64(*val, os.setup.display_fmt);
            let txt = truncate_chars(&txt, 34);
            let fg_val = if sel { SHIFT_YELLOW } else { BLACK };
            c.draw_text(card_x + 102, ry + 10, &txt, fg_val, 1);
        }
    }

    // Bottom info / live preview panel
    let (info_y, info_h) = (BODY_Y + 120, 42);
    c.fill_rect(card_x, info_y, card_w, info_h, WHITE);
    c.stroke_rect(card_x, info_y, card_w, info_h, CARD_BORDER);
    c.fill_rect(card_x, info_y, card_w, 2, CASIO_BLUE);

    if os.table.editing {
        let name = rows[os.table.set_row.min(2)].0;
        c.draw_text(card_x + 8, info_y + 7, &format!("Edit {name}"), CASIO_BLUE_DARK, 1);
        c.draw_text_right(card_x + card_w - 8, info_y + 7, "◀▶:Cur  EXE:Next", INK_MUTED, 1);
        match parse_setting_val(&os.table.edit.buf, &os.ctx) {
            Some(v) if os.table.set_row == 2 && v.abs() < 1e-6 => {
                c.draw_text(card_x + 8, info_y + 24, "Step must be > 0", CASIO_RED, 1);
            }
            Some(v) => {
                let txt = format!("= {}", format_f64(v, os.setup.display_fmt));
                c.draw_text(card_x + 8, info_y + 24, &truncate_chars(&txt, 48), BLACK, 1);
            }
            None if os.table.edit.buf.trim().is_empty() => {
                c.draw_text(card_x + 8, info_y + 24, "Type value (e.g. -2.5 or π÷2)", INK_MUTED, 1);
            }
            None => {
                c.draw_text(card_x + 8, info_y + 24, "Invalid expression", CASIO_RED, 1);
            }
        }
    } else {
        let s0 = format_f64(os.table.start, os.setup.display_fmt);
        let s1 = format_f64(os.table.end, os.setup.display_fmt);
        let st = format_f64(safe_step(os.table.step), os.setup.display_fmt);
        let range = format!("X: {s0} → {s1}  (step {st})");
        c.draw_text(card_x + 8, info_y + 7, &truncate_chars(&range, 48), BLACK, 1);

        // Active Y1..Y3 formulas strip
        let mut x = card_x + 8;
        let max_x = card_x + card_w - 8;
        let mut any_fn = false;
        for fi in 0..3 {
            let f = os.ctx.y_funcs[fi].trim();
            if f.is_empty() { continue; }
            any_fn = true;
            let tag = format!("Y{}=", fi + 1);
            let tag_w = Canvas::measure_text(&tag, 1);
            let remain_px = max_x - (x + tag_w);
            if remain_px < 21 { break; }
            let max_f_chars = ((remain_px / 7) as usize).min(14);
            let f_disp = truncate_chars(f, max_f_chars);
            let f_w = Canvas::measure_text(&f_disp, 1);
            c.draw_text(x, info_y + 24, &tag, GRAPH_COLORS[fi], 1);
            c.draw_text(x + tag_w, info_y + 24, &f_disp, BLACK, 1);
            x += tag_w + f_w + 12;
        }
        if !any_fn {
            c.draw_text(card_x + 8, info_y + 24, "No Y1..Y3 functions defined", INK_MUTED, 1);
        }
    }

    let sk = if os.table.editing {
        [None, None, None, None, SoftKey::action("CLR"), SoftKey::selected("TABL")]
    } else {
        [SoftKey::action("EDIT"), None, None, None, SoftKey::action("INIT"), SoftKey::selected("TABL")]
    };
    draw_softkey_bar(c, &sk);
}

fn render_setting_edit_box(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, edit: &crate::os::edit::TextEdit) {
    c.fill_rect(x, y, w, h, WHITE);
    c.stroke_rect(x, y, w, h, SHIFT_YELLOW);

    let chars: Vec<char> = edit.buf.chars().collect();
    let cur = edit.cursor.min(chars.len());
    let max_vis = ((w - 10) / 7).max(4) as usize;
    let start = if cur > max_vis { cur - max_vis } else { 0 };
    let end = (start + max_vis).min(chars.len());
    let visible: String = chars[start..end].iter().collect();

    let tx = x + 5;
    let ty = y + 6;
    c.draw_text(tx, ty, &visible, BLACK, 1);
    let cx = tx + ((cur - start) as i32) * 7 - 1;
    c.fill_rect(cx, y + 3, 1, h - 6, CASIO_BLUE_DARK);
    c.fill_rect(cx - 1, y + 3, 3, 1, CASIO_BLUE);
    c.fill_rect(cx - 1, y + h - 4, 3, 1, CASIO_BLUE);
}

fn render_table_sheet(os: &Cg50Os, c: &mut Canvas) {
    let row_count = table_row_count(os.table.start, os.table.end, os.table.step);
    let active_idx = os.table.scroll.min(row_count - 1);
    let top_idx = active_idx.saturating_sub(VISIBLE_ROWS - 1);
    let has_scroll = row_count > VISIBLE_ROWS;

    let (tx, ty) = (if has_scroll { 3 } else { 4 }, BODY_Y + 2);
    let cw = if has_scroll { 93 } else { 94 };
    let tw = cw * 4;
    let (header_h, row_h) = (19, 20);
    let total_h = header_h + (VISIBLE_ROWS as i32) * row_h + 1;

    // Header background & color-coded accents
    c.fill_vgradient(tx + 1, ty + 1, tw - 1, header_h - 1, STATUS_TOP, ROW_ALT);
    let headers: [(&str, Rgba, Rgba); 4] = [
        ("X", BLACK, CASIO_BLUE_DARK),
        ("Y1", GRAPH_COLORS[0], GRAPH_COLORS[0]),
        ("Y2", GRAPH_COLORS[1], GRAPH_COLORS[1]),
        ("Y3", GRAPH_COLORS[2], GRAPH_COLORS[2]),
    ];
    for (col, &(lbl, txt_col, bar_col)) in headers.iter().enumerate() {
        let cx0 = tx + (col as i32) * cw;
        c.fill_rect(cx0 + 1, ty + 1, cw - 1, 2, bar_col);
        c.draw_text_centered(cx0 + cw / 2, ty + 7, lbl, txt_col, 1);
        if col > 0 {
            c.fill_rect(cx0, ty + 1, 1, header_h - 1, CARD_BORDER);
        }
    }
    c.fill_rect(tx, ty + header_h, tw + 1, 1, SOFTKEY_BORDER);

    // 5 visible rows
    for r in 0..VISIBLE_ROWS {
        let row_y = ty + header_h + 1 + (r as i32) * row_h;
        let idx = top_idx + r;
        let valid = idx < row_count;
        let is_active = valid && idx == active_idx;

        let bg = if is_active {
            CASIO_BLUE_DARK
        } else if r % 2 == 1 {
            ROW_ALT
        } else {
            WHITE
        };
        c.fill_rect(tx + 1, row_y, tw - 1, row_h - 1, bg);

        let vdiv_col = if is_active { ROW_DIV_ACTIVE } else { GRID_LIGHT };
        for col in 1..4 {
            c.fill_rect(tx + col * cw, row_y, 1, row_h - 1, vdiv_col);
        }
        if r + 1 < VISIBLE_ROWS {
            c.fill_rect(tx + 1, row_y + row_h - 1, tw - 1, 1, GRID_LIGHT);
        }

        if !valid { continue; }

        let x = table_x(os.table.start, os.table.end, os.table.step, idx);
        let x_txt = format_table_cell(x, os.setup.display_fmt, 11);
        c.draw_text_right(tx + cw - 5, row_y + 6, &x_txt, if is_active { WHITE } else { BLACK }, 1);

        for fi in 0..3 {
            let cell_left = tx + ((fi + 1) as i32) * cw;
            let cell_right = cell_left + cw - 5;
            if os.ctx.y_funcs[fi].trim().is_empty() {
                c.draw_text_centered(cell_left + cw / 2, row_y + 6, "-", if is_active { MUTED_ON_DARK } else { INK_MUTED }, 1);
            } else {
                match eval_with_x(&os.ctx.y_funcs[fi], x, &os.ctx) {
                    Ok(v) if v.is_finite() => {
                        let s = format_table_cell(v, os.setup.display_fmt, 11);
                        let col = if is_active { WHITE } else { GRAPH_COLORS[fi] };
                        c.draw_text_right(cell_right, row_y + 6, &s, col, 1);
                    }
                    _ => {
                        let col = if is_active { SHIFT_YELLOW } else { CASIO_RED };
                        c.draw_text_right(cell_right, row_y + 6, "ERROR", col, 1);
                    }
                }
            }
        }
    }

    // Crisp outer table border
    c.stroke_rect(tx, ty, tw + 1, total_h, SOFTKEY_BORDER);

    // Optional right-edge scrollbar when table spans > 5 rows
    if has_scroll {
        let track_x = tx + tw + 2;
        let track_y = ty + header_h;
        let track_h = (VISIBLE_ROWS as i32) * row_h + 1;
        c.fill_rect(track_x, track_y, 4, track_h, GRID_LIGHT);
        let thumb_h = (((VISIBLE_ROWS as i32) * track_h) / (row_count as i32)).clamp(12, track_h);
        let max_top = (row_count - VISIBLE_ROWS).max(1);
        let thumb_off = ((top_idx as i32) * (track_h - thumb_h)) / (max_top as i32);
        c.fill_rect(track_x, track_y + thumb_off, 4, thumb_h, CASIO_BLUE);
    }

    // Casio bottom-right exact / full value bar for active row's X and Y1
    render_bottom_value_bar(os, c, active_idx, row_count);

    draw_softkey_bar(c, &[
        SoftKey::action("FORM"),
        None,
        None,
        None,
        SoftKey::action("SET"),
        SoftKey::selected("G-CON"),
    ]);
}

fn render_bottom_value_bar(os: &Cg50Os, c: &mut Canvas, active_idx: usize, row_count: usize) {
    let (bx, by, bw, bh) = (3, SOFTKEY_Y - 43, 378, 40);
    let split_x = 144;
    let cy = by + 21;

    c.fill_rect(bx, by, bw, bh, WHITE);
    c.stroke_rect(bx, by, bw, bh, SOFTKEY_BORDER);
    c.fill_rect(bx, by, bw, 2, CASIO_BLUE);
    c.fill_rect(split_x, by + 2, 1, bh - 3, CARD_BORDER);

    // Left compartment: Active X value
    let active_x = table_x(os.table.start, os.table.end, os.table.step, active_idx);
    c.draw_text(bx + 7, by + 5, "X", CASIO_BLUE_DARK, 1);
    let (xw, _) = draw_bounded_value_right(
        c,
        split_x - 6,
        cy,
        split_x - bx - 28,
        active_x,
        os.setup.display_fmt,
        os.setup.math_io,
        os.setup.mixed_frac,
        BLACK,
    );
    let row_lbl = format!("{}/{}", active_idx + 1, row_count);
    let rw = Canvas::measure_text(&row_lbl, 1);
    if (bx + 7 + rw + 8) < (split_x - 6 - xw) {
        c.draw_text(bx + 7, by + 27, &row_lbl, INK_MUTED, 1);
    }

    // Right compartment: Active Y1 (or first non-empty Y1..Y3) exact/full value
    let target_fi = if !os.ctx.y_funcs[0].trim().is_empty() {
        0
    } else {
        (0..3).find(|&i| !os.ctx.y_funcs[i].trim().is_empty()).unwrap_or(0)
    };
    let y_color = GRAPH_COLORS[target_fi];
    c.fill_rect(split_x + 1, by + 2, 2, bh - 3, y_color);
    let y_lbl = format!("Y{}", target_fi + 1);
    c.draw_text(split_x + 8, by + 5, &y_lbl, y_color, 1);

    let val_right = bx + bw - 7;
    if os.ctx.y_funcs[target_fi].trim().is_empty() {
        c.draw_text_right(val_right, cy - 4, "-", INK_MUTED, 1);
        return;
    }

    match eval_with_x(&os.ctx.y_funcs[target_fi], active_x, &os.ctx) {
        Ok(y_val) if y_val.is_finite() => {
            let max_w = val_right - (split_x + 30);
            let (yw, showed_exact) = draw_bounded_value_right(
                c,
                val_right,
                cy,
                max_w,
                y_val,
                os.setup.display_fmt,
                os.setup.math_io,
                os.setup.mixed_frac,
                BLACK,
            );
            if showed_exact {
                let dec_hint = format!("={}", format_f64(y_val, os.setup.display_fmt));
                let hw = Canvas::measure_text(&dec_hint, 1);
                if (split_x + 8 + hw + 10) < (val_right - yw) {
                    c.draw_text(split_x + 8, by + 27, &dec_hint, INK_MUTED, 1);
                }
            }
        }
        _ => {
            c.draw_text_right(val_right, cy - 4, "Math ERROR", CASIO_RED, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sh7305_core::HostWallClock;

    fn tap(os: &mut Cg50Os, key: KeyId) {
        os.set_key(key, true);
        os.set_key(key, false);
        os.step_frame();
    }

    #[test]
    fn table_scrolling_clamps_to_range_and_renders_exact_bottom_bar() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key7); // Open App [7] Table
        assert_eq!(os.mode, ScreenMode::App(AppId::Table));
        assert_eq!(os.table.view, TableView::Sheet);
        assert_eq!(os.table.scroll, 0);

        // Default range -3..5 step 1 has 9 rows (indices 0..=8)
        for _ in 0..20 {
            tap(&mut os, KeyId::Down);
        }
        assert_eq!(os.table.scroll, 8);

        for _ in 0..20 {
            tap(&mut os, KeyId::Up);
        }
        assert_eq!(os.table.scroll, 0);

        // At X=-3, Y1 = 0.3(-27) - (-3) = -5.1 = -51/10 -> exact fraction bar rendered inside bottom bar
        let cy = SOFTKEY_Y - 43 + 21; // y = 170, fraction bar at y = 169
        let bar_px = (300..375)
            .filter(|&x| os.canvas.pixels[(((cy - 1) as usize) * 384 + x) * 4] < 100)
            .count();
        assert!(bar_px >= 14, "expected stacked fraction bar in bottom-right readout, got {bar_px}");

        // Switching math_io off renders decimal in bottom bar instead of stacked fraction
        os.setup.math_io = false;
        os.render();
        let dec_bar_px = (340..375)
            .filter(|&x| os.canvas.pixels[(((cy - 1) as usize) * 384 + x) * 4] < 100)
            .count();
        assert!(dec_bar_px < 14, "expected decimal output without fraction bar in Line mode, got {dec_bar_px}");
    }

    #[test]
    fn table_setting_supports_negative_decimal_cursor_edit_and_gcon() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key7); // Table
        tap(&mut os, KeyId::F5);   // SET
        assert_eq!(os.table.view, TableView::Set);
        assert_eq!(os.table.set_row, 0);

        // Type -1.5 with cursor edit: type "-15", Left, ".", EXE -> Start = -1.5, advances to End
        for k in [KeyId::Neg, KeyId::Key1, KeyId::Key5, KeyId::Left, KeyId::Dot, KeyId::Exe] {
            tap(&mut os, k);
        }
        assert!((os.table.start - (-1.5)).abs() < 1e-9);
        assert_eq!(os.table.set_row, 1);

        // Type "2.5" EXE -> End = 2.5, advances to Step
        for k in [KeyId::Key2, KeyId::Dot, KeyId::Key5, KeyId::Exe] {
            tap(&mut os, k);
        }
        assert!((os.table.end - 2.5).abs() < 1e-9);
        assert_eq!(os.table.set_row, 2);

        // Type "0.5" EXE -> Step = 0.5, wraps to Start
        for k in [KeyId::Key0, KeyId::Dot, KeyId::Key5, KeyId::Exe] {
            tap(&mut os, k);
        }
        assert!((os.table.step - 0.5).abs() < 1e-9);
        assert_eq!(os.table.set_row, 0);

        // F6 TABL jumps back to Sheet
        tap(&mut os, KeyId::F6);
        assert_eq!(os.table.view, TableView::Sheet);
        assert_eq!(table_row_count(os.table.start, os.table.end, os.table.step), 9);

        // F6 G-CON switches cleanly to Graph Plot view
        tap(&mut os, KeyId::F6);
        assert_eq!(os.mode, ScreenMode::App(AppId::Graph));
        assert_eq!(os.graph.view, GraphView::Plot);
    }
}
