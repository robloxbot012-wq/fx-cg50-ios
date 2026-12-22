use sh7305_core::KeyId;

use crate::display::*;
use crate::math::{compute_linear_reg, compute_one_var, compute_quad_reg, eval_readonly, format_f64, EvalContext, Value};
use crate::os::edit::TextEdit;
use crate::os::extra_states::StatsView;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlotMode {
    Scatter,
    Linear,
    Quad,
}

const TAG_PLOT_SCAT: &str = "__stat:scat";
const TAG_PLOT_LIN: &str = "__stat:lin";
const TAG_PLOT_QUAD: &str = "__stat:quad";
const TAG_COPIED: &str = "__stat:copied";

fn get_plot_mode(os: &Cg50Os) -> PlotMode {
    if os.stats.editing {
        return PlotMode::Linear;
    }
    match os.stats.edit.buf.as_str() {
        TAG_PLOT_SCAT => PlotMode::Scatter,
        TAG_PLOT_QUAD => PlotMode::Quad,
        _ => PlotMode::Linear,
    }
}

fn set_plot_mode(os: &mut Cg50Os, mode: PlotMode) {
    os.stats.editing = false;
    let tag = match mode {
        PlotMode::Scatter => TAG_PLOT_SCAT,
        PlotMode::Linear => TAG_PLOT_LIN,
        PlotMode::Quad => TAG_PLOT_QUAD,
    };
    os.stats.edit.set(tag);
}

fn return_to_sheet(os: &mut Cg50Os) {
    os.stats.editing = false;
    os.stats.edit.clear();
    os.stats.view = StatsView::Sheet;
}

fn parse_stat_entry(raw: &str, ctx: &EvalContext) -> Option<f64> {
    let norm = raw.trim().replace('−', "-");
    if norm.is_empty() {
        return None;
    }
    if let Ok(v) = norm.parse::<f64>() {
        if v.is_finite() {
            return Some(if v.abs() < 1e-15 { 0.0 } else { v });
        }
    }
    if let Ok(val) = eval_readonly(&norm, ctx) {
        let v = match val {
            Value::Real(x) => Some(x),
            Value::Exact(r) => Some(r.to_f64()),
            Value::Complex(re, im) if im.abs() < 1e-12 => Some(re),
            _ => None,
        };
        if let Some(x) = v.filter(|x| x.is_finite()) {
            return Some(if x.abs() < 1e-15 { 0.0 } else { x });
        }
    }
    None
}

fn commit_edit(os: &mut Cg50Os, row_delta: isize) {
    let trimmed = os.stats.edit.buf.trim().to_string();
    if trimmed.is_empty() {
        os.stats.editing = false;
        os.stats.edit.clear();
        return;
    }
    if let Some(v) = parse_stat_entry(&trimmed, &os.ctx) {
        let col = os.stats.col;
        let row = os.stats.row;
        let l = &mut os.stats.lists[col];
        if row < l.len() {
            l[row] = v;
        } else {
            l.push(v);
        }
        os.stats.editing = false;
        os.stats.edit.clear();
        let max_row = os.stats.lists[col].len();
        if row_delta > 0 {
            os.stats.row = (row + row_delta as usize).min(max_row);
        } else if row_delta < 0 {
            os.stats.row = row.saturating_sub((-row_delta) as usize);
        }
    }
}

fn is_numeric_start(key: KeyId, shift: bool, alpha: bool) -> Option<&'static str> {
    if alpha {
        return None;
    }
    if shift {
        return match key {
            KeyId::Exp => Some("π"),
            KeyId::Square => Some("√("),
            _ => None,
        };
    }
    match key {
        KeyId::Key0 | KeyId::Key1 | KeyId::Key2 | KeyId::Key3 | KeyId::Key4 |
        KeyId::Key5 | KeyId::Key6 | KeyId::Key7 | KeyId::Key8 | KeyId::Key9 |
        KeyId::Dot | KeyId::Neg | KeyId::Sub | KeyId::Add | KeyId::LParen => {
            key_to_token(key, false, false)
        }
        _ => None,
    }
}

fn is_edit_token(key: KeyId, shift: bool, alpha: bool) -> Option<&'static str> {
    if alpha {
        return None;
    }
    if shift {
        return match key {
            KeyId::Exp => Some("π"),
            KeyId::Square => Some("√("),
            _ => None,
        };
    }
    match key {
        KeyId::Key0 | KeyId::Key1 | KeyId::Key2 | KeyId::Key3 | KeyId::Key4 |
        KeyId::Key5 | KeyId::Key6 | KeyId::Key7 | KeyId::Key8 | KeyId::Key9 |
        KeyId::Dot | KeyId::Exp | KeyId::Neg | KeyId::Sub | KeyId::Add |
        KeyId::Mul | KeyId::Div | KeyId::Frac | KeyId::LParen | KeyId::RParen |
        KeyId::Power | KeyId::Square => key_to_token(key, false, false),
        _ => None,
    }
}

fn format_graph_num(v: f64) -> String {
    let v = if v.abs() < 1e-12 { 0.0 } else { v };
    if v != 0.0 && (v.abs() >= 1e7 || v.abs() < 1e-4) {
        format!("{:.6e}", v)
    } else {
        let s = format!("{:.6}", v);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
    }
}

fn copy_reg_to_y1(os: &mut Cg50Os, is_quad: bool) {
    let (xs, ys) = (&os.stats.lists[0], &os.stats.lists[1]);
    let eq = if is_quad {
        compute_quad_reg(xs, ys).ok().map(|r| {
            let b_sign = if r.b < 0.0 { "-" } else { "+" };
            let c_sign = if r.c < 0.0 { "-" } else { "+" };
            format!(
                "{}*X^2{}{}*X{}{}",
                format_graph_num(r.a),
                b_sign,
                format_graph_num(r.b.abs()),
                c_sign,
                format_graph_num(r.c.abs())
            )
        })
    } else {
        compute_linear_reg(xs, ys).ok().map(|r| {
            let b_sign = if r.b < 0.0 { "-" } else { "+" };
            format!(
                "{}*X{}{}",
                format_graph_num(r.a),
                b_sign,
                format_graph_num(r.b.abs())
            )
        })
    };
    if let Some(expr) = eq {
        os.ctx.y_funcs[0] = expr;
        os.graph.active[0] = true;
        os.stats.editing = false;
        os.stats.edit.set(TAG_COPIED);
    }
}

pub fn handle_stats_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    match os.stats.view {
        StatsView::OneVar => {
            if matches!(key, KeyId::Exit | KeyId::Exe | KeyId::F6) {
                return_to_sheet(os);
            }
            return;
        }
        StatsView::LinReg => {
            match key {
                KeyId::F6 => {
                    set_plot_mode(os, PlotMode::Linear);
                    os.stats.view = StatsView::Plot;
                }
                KeyId::F5 => copy_reg_to_y1(os, false),
                KeyId::Exit | KeyId::Exe | KeyId::F1 => return_to_sheet(os),
                _ => {}
            }
            return;
        }
        StatsView::QuadReg => {
            match key {
                KeyId::F6 => {
                    set_plot_mode(os, PlotMode::Quad);
                    os.stats.view = StatsView::Plot;
                }
                KeyId::F5 => copy_reg_to_y1(os, true),
                KeyId::Exit | KeyId::Exe | KeyId::F1 => return_to_sheet(os),
                _ => {}
            }
            return;
        }
        StatsView::Plot => {
            match key {
                KeyId::F1 => set_plot_mode(os, PlotMode::Scatter),
                KeyId::F2 => set_plot_mode(os, PlotMode::Linear),
                KeyId::F3 => set_plot_mode(os, PlotMode::Quad),
                KeyId::F4 => {
                    let next = if get_plot_mode(os) == PlotMode::Quad {
                        StatsView::QuadReg
                    } else {
                        StatsView::LinReg
                    };
                    os.stats.edit.clear();
                    os.stats.view = next;
                }
                KeyId::Exit | KeyId::Exe | KeyId::F6 => return_to_sheet(os),
                _ => {}
            }
            return;
        }
        StatsView::Sheet => {}
    }

    if os.stats.editing {
        match key {
            KeyId::Exit => {
                os.stats.editing = false;
                os.stats.edit.clear();
            }
            KeyId::Left => os.stats.edit.move_left(),
            KeyId::Right => os.stats.edit.move_right(),
            KeyId::Del => os.stats.edit.backspace(),
            KeyId::AcOn => {
                if os.stats.edit.buf.is_empty() {
                    os.stats.editing = false;
                } else {
                    os.stats.edit.clear();
                }
            }
            KeyId::Exe => commit_edit(os, 1),
            KeyId::Down => commit_edit(os, 1),
            KeyId::Up => commit_edit(os, -1),
            _ => {
                if let Some(tok) = is_edit_token(key, shift, alpha) {
                    os.stats.edit.insert_str(tok);
                }
            }
        }
        return;
    }

    match key {
        KeyId::Up => os.stats.row = os.stats.row.saturating_sub(1),
        KeyId::Down => os.stats.row = (os.stats.row + 1).min(os.stats.lists[os.stats.col].len()),
        KeyId::Left => {
            os.stats.col = (os.stats.col + 3) % 4;
            os.stats.row = os.stats.row.min(os.stats.lists[os.stats.col].len());
        }
        KeyId::Right => {
            os.stats.col = (os.stats.col + 1) % 4;
            os.stats.row = os.stats.row.min(os.stats.lists[os.stats.col].len());
        }
        KeyId::Exe => {
            os.stats.row = (os.stats.row + 1).min(os.stats.lists[os.stats.col].len());
        }
        KeyId::F1 => {
            set_plot_mode(os, PlotMode::Linear);
            os.stats.view = StatsView::Plot;
        }
        KeyId::F2 => {
            os.stats.edit.clear();
            os.stats.view = StatsView::OneVar;
        }
        KeyId::F3 => {
            os.stats.edit.clear();
            os.stats.view = StatsView::LinReg;
        }
        KeyId::F4 => {
            os.stats.edit.clear();
            os.stats.view = StatsView::QuadReg;
        }
        KeyId::F5 | KeyId::Del => {
            let l = &mut os.stats.lists[os.stats.col];
            if os.stats.row < l.len() {
                l.remove(os.stats.row);
                if os.stats.row > l.len() {
                    os.stats.row = l.len();
                }
            }
        }
        KeyId::F6 => {
            os.stats.lists[os.stats.col].clear();
            os.stats.row = 0;
        }
        _ => {
            if let Some(tok) = is_numeric_start(key, shift, alpha) {
                os.stats.edit.set(tok);
                os.stats.editing = true;
            }
        }
    }
}

pub fn render_stats(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    match os.stats.view {
        StatsView::Sheet => render_sheet(os, c),
        StatsView::OneVar => render_one_var(os, c),
        StatsView::LinReg | StatsView::QuadReg => render_reg(os, c),
        StatsView::Plot => render_stat_plot(os, c),
    }
}

fn fit_cell_text(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('▸');
    out
}

fn draw_edit_right(
    c: &mut Canvas,
    right_x: i32,
    y: i32,
    edit: &TextEdit,
    max_chars: usize,
    fg: Rgba,
    cursor_col: Rgba,
) {
    let chars: Vec<char> = edit.buf.chars().collect();
    let total = chars.len();
    let cur = edit.cursor.min(total);
    let (vis, rel_cur) = if total <= max_chars {
        (edit.buf.clone(), cur)
    } else {
        let win = max_chars.saturating_sub(1).max(1);
        let start = if cur > win { cur - win } else { 0 };
        let end = (start + win).min(total);
        let mut s = String::new();
        let mut rc = cur - start;
        if start > 0 {
            s.push('◀');
            rc += 1;
        }
        for &ch in &chars[start..end] {
            s.push(ch);
        }
        (s, rc)
    };
    let text_w = Canvas::measure_text(&vis, 1);
    let start_x = right_x - text_w - 2;
    c.draw_text(start_x, y, &vis, fg, 1);
    let caret_x = start_x + (rel_cur as i32) * 7;
    c.fill_rect(caret_x, y - 1, 2, 9, cursor_col);
}

fn render_sheet(os: &Cg50Os, c: &mut Canvas) {
    const VISIBLE_ROWS: usize = 6;
    const HEADER_H: i32 = 19;
    const ROW_H: i32 = 21;
    const GUTTER_W: i32 = 27;
    const COL_W: i32 = 89;
    const BAR_Y: i32 = SOFTKEY_Y - 23; // 169

    let scroll_top = os.stats.row.saturating_sub(VISIBLE_ROWS - 1);
    let max_list_len = os.stats.lists.iter().map(Vec::len).max().unwrap_or(0);

    // Column header band (y = 24..43)
    c.fill_rect(0, BODY_Y, GUTTER_W, HEADER_H, ROW_ALT);
    if scroll_top > 0 {
        c.draw_text_centered(GUTTER_W / 2, BODY_Y + 5, "▲", CASIO_BLUE_DARK, 1);
    } else if max_list_len >= VISIBLE_ROWS {
        c.draw_text_centered(GUTTER_W / 2, BODY_Y + 5, "▼", INK_MUTED, 1);
    }
    c.fill_rect(GUTTER_W, BODY_Y, 1, BAR_Y - BODY_Y, SOFTKEY_BORDER);

    for col in 0..4 {
        let x = GUTTER_W + 1 + (col as i32) * COL_W;
        let is_cur_col = col == os.stats.col;
        let hdr_bg = if is_cur_col { CASIO_BLUE_LIGHT } else { ROW_ALT };
        let hdr_fg = if is_cur_col { CASIO_BLUE_DARK } else { BLACK };
        c.fill_rect(x, BODY_Y, COL_W - 1, HEADER_H, hdr_bg);
        if is_cur_col {
            c.fill_rect(x, BODY_Y, COL_W - 1, 2, CASIO_BLUE);
        }
        c.draw_text_centered(x + (COL_W - 1) / 2, BODY_Y + 6, &format!("List {}", col + 1), hdr_fg, 1);
        c.fill_rect(x + COL_W - 1, BODY_Y, 1, HEADER_H, CARD_BORDER);
    }
    c.fill_rect(0, BODY_Y + HEADER_H, 384, 1, SOFTKEY_BORDER);

    // 6 crisp bordered data rows (y = 44..169)
    for vis_r in 0..VISIBLE_ROWS {
        let data_r = scroll_top + vis_r;
        let y = BODY_Y + HEADER_H + 1 + (vis_r as i32) * ROW_H;
        let is_cur_row = data_r == os.stats.row;

        // Row index gutter
        c.fill_rect(0, y, GUTTER_W, ROW_H - 1, if is_cur_row { CASIO_BLUE_LIGHT } else { ROW_ALT });
        c.draw_text_centered(
            GUTTER_W / 2,
            y + 6,
            &format!("{}", data_r + 1),
            if is_cur_row { CASIO_BLUE_DARK } else { INK_MUTED },
            1,
        );

        for col in 0..4 {
            let x = GUTTER_W + 1 + (col as i32) * COL_W;
            let sel = is_cur_row && col == os.stats.col;
            let bg = if sel { CASIO_BLUE_DARK } else { WHITE };
            c.fill_rect(x, y, COL_W - 1, ROW_H - 1, bg);
            c.fill_rect(x + COL_W - 1, y, 1, ROW_H, GRID_LIGHT);

            if sel && os.stats.editing {
                draw_edit_right(c, x + COL_W - 5, y + 6, &os.stats.edit, 10, WHITE, SHIFT_YELLOW);
            } else if let Some(&v) = os.stats.lists[col].get(data_r) {
                let raw = format_f64(v, os.setup.display_fmt);
                let cell_txt = fit_cell_text(&raw, 11);
                c.draw_text_right(x + COL_W - 5, y + 6, &cell_txt, if sel { WHITE } else { BLACK }, 1);
            }
        }
        // Crisp right edge of table
        c.fill_rect(383, y, 1, ROW_H, CARD_BORDER);
        if vis_r + 1 < VISIBLE_ROWS {
            c.fill_rect(0, y + ROW_H - 1, 384, 1, GRID_LIGHT);
            c.fill_rect(GUTTER_W, y, 1, ROW_H, SOFTKEY_BORDER);
        }
    }
    // Ensure vertical gutter line and right border stay crisp top-to-bottom
    c.fill_rect(GUTTER_W, BODY_Y, 1, BAR_Y - BODY_Y, SOFTKEY_BORDER);
    c.fill_rect(383, BODY_Y, 1, BAR_Y - BODY_Y, CARD_BORDER);

    // Casio bottom cell readout & edit bar (y = 169..192)
    c.fill_rect(0, BAR_Y, 384, 1, SOFTKEY_BORDER);
    c.fill_rect(0, BAR_Y + 1, 384, SOFTKEY_Y - BAR_Y - 1, WHITE);
    c.fill_rect(0, BAR_Y + 1, 86, SOFTKEY_Y - BAR_Y - 1, ROW_ALT);
    c.fill_rect(86, BAR_Y + 1, 1, SOFTKEY_Y - BAR_Y - 1, CARD_BORDER);

    let cell_label = format!("List {}[{}]", os.stats.col + 1, os.stats.row + 1);
    c.draw_text_centered(43, BAR_Y + 8, &cell_label, CASIO_BLUE_DARK, 1);

    if os.stats.editing {
        draw_edit_right(c, 376, BAR_Y + 8, &os.stats.edit, 38, BLACK, CASIO_BLUE);
    } else if let Some(&v) = os.stats.lists[os.stats.col].get(os.stats.row) {
        let exact = format_f64(v, os.setup.display_fmt);
        c.draw_text_right(376, BAR_Y + 8, &exact, BLACK, 1);
    }

    draw_softkey_bar(
        c,
        &[
            SoftKey::action("GRPH"),
            SoftKey::action("1VAR"),
            SoftKey::action("ax+b"),
            SoftKey::action("ax²+"),
            SoftKey::action("DEL"),
            SoftKey::action("CLR"),
        ],
    );
}

fn draw_header(c: &mut Canvas, title: &str, right_tag: &str) {
    c.fill_rect(0, BODY_Y, 384, 18, ROW_ALT);
    c.fill_rect(0, BODY_Y + 18, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 5, title, BLACK, 1);
    if !right_tag.is_empty() {
        c.draw_text_right(374, BODY_Y + 5, right_tag, CASIO_BLUE_DARK, 1);
    }
}

fn draw_error_box(c: &mut Canvas, title: &str, detail: &str) {
    c.fill_rect(28, BODY_Y + 46, 328, 64, ROW_ALT);
    c.stroke_rect(28, BODY_Y + 46, 328, 64, CASIO_RED);
    c.fill_rect(28, BODY_Y + 46, 328, 2, CASIO_RED);
    c.draw_text_centered(192, BODY_Y + 62, title, CASIO_RED, 1);
    c.draw_text_centered(192, BODY_Y + 84, detail, INK_MUTED, 1);
}

fn median_slice(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

/// Computes Casio fx-CG50 Standard Q1, Med, Q3 directly from List 1.
fn compute_casio_quartiles(xs: &[f64]) -> Option<(f64, f64, f64)> {
    if xs.is_empty() {
        return None;
    }
    let mut sorted = xs.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    if n == 1 {
        return Some((sorted[0], sorted[0], sorted[0]));
    }
    let q1 = median_slice(&sorted[..n / 2]);
    let med = median_slice(&sorted);
    let q3 = median_slice(&sorted[(n + 1) / 2..]);
    Some((q1, med, q3))
}

fn draw_xbar(c: &mut Canvas, x: i32, y: i32, col: Rgba) {
    c.fill_rect(x, y, 6, 1, col);
    c.draw_text(x, y, "x", col, 1);
}

fn render_one_var(os: &Cg50Os, c: &mut Canvas) {
    draw_header(c, "1-Variable", "List 1");
    let xs = &os.stats.lists[0];
    match (compute_one_var(xs), compute_casio_quartiles(xs)) {
        (Ok(s), Some((q1, med, q3))) => {
            let fmt = os.setup.display_fmt;
            let sx_str = if s.n > 1 { format_f64(s.s_x, fmt) } else { "---".into() };
            let rows: [(Option<&str>, String); 11] = [
                (None, format_f64(s.mean, fmt)), // x-bar drawn cleanly with macron
                (Some("Σx"), format_f64(s.sum_x, fmt)),
                (Some("Σx²"), format_f64(s.sum_x2, fmt)),
                (Some("σx"), format_f64(s.sigma_x, fmt)),
                (Some("sx"), sx_str),
                (Some("n"), format!("{}", s.n)),
                (Some("minX"), format_f64(s.min_x, fmt)),
                (Some("Q1"), format_f64(q1, fmt)),
                (Some("Med"), format_f64(med, fmt)),
                (Some("Q3"), format_f64(q3, fmt)),
                (Some("maxX"), format_f64(s.max_x, fmt)),
            ];

            let (tx, ty, tw, rh) = (12, BODY_Y + 21, 360, 13);
            let th = (rows.len() as i32) * rh + 1; // 144px: y = 45..189
            c.stroke_rect(tx, ty, tw, th, CARD_BORDER);

            for (i, (lbl, val)) in rows.iter().enumerate() {
                let ry = ty + 1 + (i as i32) * rh;
                let bg = if i % 2 == 1 { ROW_ALT } else { WHITE };
                c.fill_rect(tx + 1, ry, tw - 2, rh - 1, bg);
                if i + 1 < rows.len() {
                    let div_col = if i == 5 { CARD_BORDER } else { GRID_LIGHT };
                    c.fill_rect(tx + 1, ry + rh - 1, tw - 2, 1, div_col);
                }
                let text_y = ry + 3;
                match lbl {
                    None => draw_xbar(c, tx + 10, text_y, CASIO_BLUE_DARK),
                    Some(name) => c.draw_text(tx + 10, text_y, name, CASIO_BLUE_DARK, 1),
                }
                c.draw_text(tx + 54, text_y, "=", INK_MUTED, 1);
                c.draw_text_right(tx + tw - 10, text_y, val, BLACK, 1);
            }
        }
        (Err(_), _) | (_, None) => {
            draw_error_box(c, "Condition ERROR", "Enter data in List 1");
        }
    }
    draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]);
}

fn compute_lin_mse(xs: &[f64], ys: &[f64], a: f64, b: f64) -> f64 {
    let n = xs.len().min(ys.len());
    if n <= 2 {
        return 0.0;
    }
    let sse: f64 = (0..n)
        .map(|i| {
            let err = ys[i] - (a * xs[i] + b);
            err * err
        })
        .sum();
    sse / ((n - 2) as f64)
}

fn compute_quad_mse(xs: &[f64], ys: &[f64], a: f64, b: f64, c_coef: f64) -> f64 {
    let n = xs.len().min(ys.len());
    if n <= 3 {
        return 0.0;
    }
    let sse: f64 = (0..n)
        .map(|i| {
            let pred = a * xs[i] * xs[i] + b * xs[i] + c_coef;
            let err = ys[i] - pred;
            err * err
        })
        .sum();
    sse / ((n - 3) as f64)
}

fn render_reg(os: &Cg50Os, c: &mut Canvas) {
    let is_lin = os.stats.view == StatsView::LinReg;
    let (xs, ys) = (&os.stats.lists[0], &os.stats.lists[1]);
    let n = xs.len().min(ys.len());
    let fmt = os.setup.display_fmt;

    if is_lin {
        draw_header(c, "LinearReg (ax+b)", "y=ax+b");
    } else {
        draw_header(c, "QuadReg (ax²+bx+c)", "y=ax²+bx+c");
    }

    let rows_res: Result<[(&'static str, f64, Rgba); 5], &'static str> = if is_lin {
        compute_linear_reg(xs, ys).map(|r| {
            let mse = compute_lin_mse(xs, ys, r.a, r.b);
            [
                ("a", r.a, BLACK),
                ("b", r.b, BLACK),
                ("r", r.r, CASIO_BLUE_DARK),
                ("r²", r.r2, CASIO_BLUE_DARK),
                ("MSe", mse, CASIO_BLUE_DARK),
            ]
        })
    } else {
        compute_quad_reg(xs, ys).map(|r| {
            let mse = compute_quad_mse(xs, ys, r.a, r.b, r.c);
            [
                ("a", r.a, BLACK),
                ("b", r.b, BLACK),
                ("c", r.c, BLACK),
                ("r²", r.r2, CASIO_BLUE_DARK),
                ("MSe", mse, CASIO_BLUE_DARK),
            ]
        })
    };

    match rows_res {
        Ok(rows) => {
            let (tx, ty, tw, rh) = (12, BODY_Y + 26, 360, 23);
            let th = (rows.len() as i32) * rh + 1; // 116px: y = 50..166
            c.stroke_rect(tx, ty, tw, th, CARD_BORDER);
            for (i, &(label, val, col)) in rows.iter().enumerate() {
                let ry = ty + 1 + (i as i32) * rh;
                let bg = if i % 2 == 1 { ROW_ALT } else { WHITE };
                c.fill_rect(tx + 1, ry, tw - 2, rh - 1, bg);
                if i + 1 < rows.len() {
                    c.fill_rect(tx + 1, ry + rh - 1, tw - 2, 1, GRID_LIGHT);
                }
                c.draw_text(tx + 12, ry + 7, label, col, 1);
                c.draw_text(tx + 46, ry + 7, "=", INK_MUTED, 1);
                c.draw_text_right(tx + tw - 12, ry + 7, &format_f64(val, fmt), BLACK, 1);
            }

            // Clean footer metadata / COPY confirmation
            let fy = ty + th + 9;
            if !os.stats.editing && os.stats.edit.buf == TAG_COPIED {
                c.draw_text(14, fy, "Copied equation to Graph Y1", CASIO_GREEN, 1);
            } else {
                c.draw_text(14, fy, "X:List 1  Y:List 2", INK_MUTED, 1);
            }
            c.draw_text_right(370, fy, &format!("n={}", n), CASIO_BLUE_DARK, 1);
        }
        Err(e) => {
            let detail = if is_lin {
                "Need >=2 valid pairs in List 1 & 2"
            } else {
                "Need >=3 valid pairs in List 1 & 2"
            };
            draw_error_box(c, e, detail);
        }
    }

    draw_softkey_bar(
        c,
        &[
            SoftKey::action("EXIT"),
            None,
            None,
            None,
            SoftKey::action("COPY"),
            SoftKey::selected("DRAW"),
        ],
    );
}

fn nice_tick_step(span: f64, target_ticks: f64) -> f64 {
    if !span.is_finite() || span <= 0.0 {
        return 1.0;
    }
    let raw = span / target_ticks.max(1.0);
    let exp = raw.log10().floor();
    let mag = 10.0_f64.powf(exp);
    let frac = raw / mag;
    let nice = if frac <= 1.2 {
        1.0
    } else if frac <= 2.5 {
        2.0
    } else if frac <= 5.5 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

fn format_compact(v: f64) -> String {
    let v = if v.abs() < 1e-11 { 0.0 } else { v };
    if v == 0.0 {
        return "0".into();
    }
    let av = v.abs();
    if av >= 1e5 || av < 1e-3 {
        let s = format!("{:.2e}", v);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = m.trim_end_matches('0').trim_end_matches('.');
        return format!("{}e{}", m, e);
    }
    let decimals = if av >= 100.0 {
        1
    } else if av >= 10.0 {
        2
    } else {
        3
    };
    let s = format!("{:.*}", decimals, v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

fn format_tick_label(v: f64) -> String {
    let v = if v.abs() < 1e-10 { 0.0 } else { v };
    if v == 0.0 {
        return "0".into();
    }
    let av = v.abs();
    if av >= 1e5 || av < 1e-3 {
        let s = format!("{:.1e}", v);
        return s;
    }
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

fn format_lin_eq(a: f64, b: f64) -> String {
    let a_s = format_compact(a);
    if b.abs() < 1e-10 {
        format!("y={}x", a_s)
    } else {
        let sign = if b < 0.0 { "-" } else { "+" };
        format!("y={}x{}{}", a_s, sign, format_compact(b.abs()))
    }
}

fn format_quad_eq(a: f64, b: f64, c_coef: f64) -> String {
    let a_s = format_compact(a);
    let mut out = format!("y={}x²", a_s);
    if b.abs() >= 1e-10 {
        let sign = if b < 0.0 { "-" } else { "+" };
        out.push_str(&format!("{}{}x", sign, format_compact(b.abs())));
    }
    if c_coef.abs() >= 1e-10 {
        let sign = if c_coef < 0.0 { "-" } else { "+" };
        out.push_str(&format!("{}{}", sign, format_compact(c_coef.abs())));
    }
    out
}

fn draw_thick_line_clipped(
    c: &mut Canvas,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    col: Rgba,
    clip: ClipRect,
) {
    c.draw_line_clipped(x0, y0, x1, y1, col, clip);
    if (y1 - y0).abs() > (x1 - x0).abs() {
        c.draw_line_clipped(x0 + 1, y0, x1 + 1, y1, col, clip);
    } else {
        c.draw_line_clipped(x0, y0 + 1, x1, y1 + 1, col, clip);
    }
}

fn draw_hollow_square(c: &mut Canvas, cx: i32, cy: i32, clip: ClipRect) {
    let half = 3;
    for dy in -half..=half {
        for dx in -half..=half {
            let (px, py) = (cx + dx, cy + dy);
            if px < clip.x0 || px >= clip.x1 || py < clip.y0 || py >= clip.y1 {
                continue;
            }
            let is_border = dx.abs() == half || dy.abs() == half;
            c.set_pixel(px, py, if is_border { CASIO_BLUE_DARK } else { WHITE });
        }
    }
}

fn render_stat_plot(os: &Cg50Os, c: &mut Canvas) {
    let (xs, ys) = (&os.stats.lists[0], &os.stats.lists[1]);
    let n = xs.len().min(ys.len());
    let mode = get_plot_mode(os);

    if n == 0 {
        draw_header(c, "StatGraph1", "List 1, List 2");
        draw_error_box(c, "Condition ERROR", "Enter data in List 1 & List 2");
        draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]);
        return;
    }

    let lin_reg = if n >= 2 { compute_linear_reg(xs, ys).ok() } else { None };
    let quad_reg = if n >= 3 { compute_quad_reg(xs, ys).ok() } else { None };

    let (mut data_xmin, mut data_xmax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut data_ymin, mut data_ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    for i in 0..n {
        data_xmin = data_xmin.min(xs[i]);
        data_xmax = data_xmax.max(xs[i]);
        data_ymin = data_ymin.min(ys[i]);
        data_ymax = data_ymax.max(ys[i]);
    }
    if mode == PlotMode::Quad {
        if let Some(r) = quad_reg {
            let span = (data_xmax - data_xmin).max(1.0);
            for k in 0..=32 {
                let x = data_xmin + (k as f64 / 32.0) * span;
                let y = r.a * x * x + r.b * x + r.c;
                if y.is_finite() {
                    data_ymin = data_ymin.min(y);
                    data_ymax = data_ymax.max(y);
                }
            }
        }
    }

    let dx = (data_xmax - data_xmin).max(1.0);
    let dy = (data_ymax - data_ymin).max(1.0);

    let (mut xmin, mut xmax) = (data_xmin - dx * 0.16, data_xmax + dx * 0.16);
    if data_xmin > 0.0 && data_xmin <= dx * 0.65 {
        xmin = -(dx * 0.15);
    } else if data_xmax < 0.0 && -data_xmax <= dx * 0.65 {
        xmax = dx * 0.15;
    }

    let (mut ymin, mut ymax) = (data_ymin - dy * 0.16, data_ymax + dy * 0.30);
    if data_ymin > 0.0 && data_ymin <= dy * 0.65 {
        ymin = -(dy * 0.16);
    } else if data_ymax < 0.0 && -data_ymax <= dy * 0.65 {
        ymax = dy * 0.25;
    }

    let (px0, py0, pw, ph) = (0, BODY_Y, 384, BODY_H);
    let clip = ClipRect { x0: px0, y0: py0, x1: px0 + pw, y1: py0 + ph };
    c.fill_rect(px0, py0, pw, ph, WHITE);

    let map_x = |x: f64| -> i32 {
        px0 + (((x - xmin) / (xmax - xmin)) * ((pw - 1) as f64)).round() as i32
    };
    let map_y = |y: f64| -> i32 {
        py0 + ph - 1 - (((y - ymin) / (ymax - ymin)) * ((ph - 1) as f64)).round() as i32
    };

    let x_step = nice_tick_step(xmax - xmin, 6.0);
    let y_step = nice_tick_step(ymax - ymin, 6.0);

    // Subtle dotted grid when Grid is enabled in Setup
    if os.setup.grid {
        let mut gx = (xmin / x_step).ceil() * x_step;
        let mut guard = 0;
        while gx <= xmax && guard < 32 {
            let sx = map_x(gx);
            if sx >= clip.x0 && sx < clip.x1 {
                let mut gy = (ymin / y_step).ceil() * y_step;
                let mut yguard = 0;
                while gy <= ymax && yguard < 32 {
                    let sy = map_y(gy);
                    if sy >= clip.y0 && sy < clip.y1 {
                        c.set_pixel(sx, sy, CARD_BORDER);
                    }
                    gy += y_step;
                    yguard += 1;
                }
            }
            gx += x_step;
            guard += 1;
        }
    }

    // Axes (true origin if on-screen, otherwise pinned spine with ticks)
    let origin_x = map_x(0.0);
    let origin_y = map_y(0.0);
    let axis_x = if origin_x >= clip.x0 + 4 && origin_x < clip.x1 - 4 {
        origin_x
    } else {
        clip.x0 + 30
    };
    let axis_y = if origin_y >= clip.y0 + 10 && origin_y < clip.y1 - 6 {
        origin_y
    } else {
        clip.y1 - 15
    };

    // Equation overlay metadata (placed in top-left, cleanly beside Y-axis if near left)
    let (eq_line1, eq_line2, has_curve) = match mode {
        PlotMode::Linear => match lin_reg {
            Some(r) => (
                format_lin_eq(r.a, r.b),
                format!("r²={}", format_compact(r.r2)),
                true,
            ),
            None => ("LinearReg".into(), "Need >=2 pts".into(), false),
        },
        PlotMode::Quad => match quad_reg {
            Some(r) => (
                format_quad_eq(r.a, r.b, r.c),
                format!("r²={}", format_compact(r.r2)),
                true,
            ),
            None => ("QuadReg".into(), "Need >=3 pts".into(), false),
        },
        PlotMode::Scatter => ("StatGraph1 (Scatter)".into(), format!("n={}", n), false),
    };
    let box_w = (Canvas::measure_text(&eq_line1, 1)
        .max(Canvas::measure_text(&eq_line2, 1))
        + 14)
        .min(260);
    let ov_x = if axis_x <= 72 { axis_x + 7 } else { 6 };
    let (ov_y, ov_h) = (BODY_Y + 4, 24);
    let ov_x1 = ov_x + box_w;
    let ov_y1 = ov_y + ov_h;

    if os.setup.axes {
        c.fill_rect(clip.x0, axis_y, pw, 1, AXIS_GRAY);
        c.fill_rect(axis_x, clip.y0, 1, ph, AXIS_GRAY);

        // Origin "0" label when true origin is inside viewport
        if origin_x == axis_x && origin_y == axis_y && axis_x >= 12 && axis_y + 12 < clip.y1 {
            c.draw_text(axis_x - 10, axis_y + 4, "0", INK_MUTED, 1);
        }

        // X-axis tick marks & crisp numeric labels
        let x_lbl_y = if axis_y + 12 < clip.y1 { axis_y + 4 } else { axis_y - 11 };
        let mut gx = (xmin / x_step).ceil() * x_step;
        let mut last_lbl_right = i32::MIN;
        let mut guard = 0;
        while gx <= xmax && guard < 32 {
            let sx = map_x(gx);
            if sx >= clip.x0 + 2 && sx < clip.x1 - 2 {
                c.fill_rect(sx, (axis_y - 2).max(clip.y0), 1, 5, AXIS_GRAY);
                if gx.abs() > x_step * 0.01 || (origin_x != axis_x) {
                    let lbl = format_tick_label(gx);
                    let lw = Canvas::measure_text(&lbl, 1);
                    let lx = sx - lw / 2;
                    let clears_axis = (lx + lw < axis_x - 3) || (lx > axis_x + 3);
                    if lx > clip.x0 + 2 && lx + lw < clip.x1 - 2 && clears_axis && lx > last_lbl_right + 6 {
                        c.draw_text(lx, x_lbl_y, &lbl, INK_MUTED, 1);
                        last_lbl_right = lx + lw;
                    }
                }
            }
            gx += x_step;
            guard += 1;
        }

        // Y-axis tick marks & crisp numeric labels
        let labels_on_left = axis_x >= 30;
        let mut gy = (ymin / y_step).ceil() * y_step;
        let mut last_lbl_top = i32::MAX;
        let mut guard = 0;
        while gy <= ymax && guard < 32 {
            let sy = map_y(gy);
            if sy >= clip.y0 + 2 && sy < clip.y1 - 2 {
                c.fill_rect((axis_x - 2).max(clip.x0), sy, 5, 1, AXIS_GRAY);
                if gy.abs() > y_step * 0.01 || (origin_y != axis_y) {
                    let lbl = format_tick_label(gy);
                    let lw = Canvas::measure_text(&lbl, 1);
                    let ly = sy - 3;
                    let clears_x_axis = (ly + 8 < axis_y - 2) || (ly > axis_y + 3);
                    let (lx, lx1) = if labels_on_left {
                        (axis_x - 4 - lw, axis_x - 4)
                    } else {
                        (axis_x + 5, axis_x + 5 + lw)
                    };
                    let hits_overlay = lx < ov_x1 + 2 && lx1 > ov_x - 2 && ly < ov_y1 + 2 && ly + 8 > ov_y - 2;
                    let clears_prev = ly + 10 < last_lbl_top;
                    if lx >= clip.x0 + 2 && lx1 < clip.x1 - 2 && ly >= clip.y0 + 2 && ly + 8 < clip.y1 && clears_x_axis && !hits_overlay && clears_prev {
                        c.draw_text(lx, ly, &lbl, INK_MUTED, 1);
                        last_lbl_top = ly;
                    }
                }
            }
            gy += y_step;
            guard += 1;
        }
    }

    // Smooth red regression curve (linear or quadratic)
    match mode {
        PlotMode::Linear => {
            if let Some(r) = lin_reg {
                let mut prev: Option<(i32, i32)> = None;
                for sx in 0..pw {
                    let x = xmin + (sx as f64 / (pw - 1) as f64) * (xmax - xmin);
                    let y = r.a * x + r.b;
                    if y.is_finite() {
                        let sy = map_y(y);
                        if let Some((lx, ly)) = prev {
                            draw_thick_line_clipped(c, lx, ly, sx, sy, CASIO_RED, clip);
                        }
                        prev = Some((sx, sy));
                    } else {
                        prev = None;
                    }
                }
            }
        }
        PlotMode::Quad => {
            if let Some(r) = quad_reg {
                let mut prev: Option<(i32, i32)> = None;
                for sx in 0..pw {
                    let x = xmin + (sx as f64 / (pw - 1) as f64) * (xmax - xmin);
                    let y = r.a * x * x + r.b * x + r.c;
                    if y.is_finite() {
                        let sy = map_y(y);
                        if let Some((lx, ly)) = prev {
                            if (sy - ly).abs() < ph * 2 {
                                draw_thick_line_clipped(c, lx, ly, sx, sy, CASIO_RED, clip);
                            }
                        }
                        prev = Some((sx, sy));
                    } else {
                        prev = None;
                    }
                }
            }
        }
        PlotMode::Scatter => {}
    }

    // Casio hollow square scatter markers (drawn cleanly on top of curve)
    for i in 0..n {
        draw_hollow_square(c, map_x(xs[i]), map_y(ys[i]), clip);
    }

    // Top-left equation overlay badge
    c.fill_rect(ov_x, ov_y, box_w, ov_h, WHITE);
    c.stroke_rect(ov_x, ov_y, box_w, ov_h, CARD_BORDER);
    c.fill_rect(ov_x, ov_y, 3, ov_h, if has_curve { CASIO_RED } else { CASIO_BLUE });
    c.draw_text(ov_x + 7, ov_y + 3, &eq_line1, if has_curve { CASIO_RED } else { CASIO_BLUE_DARK }, 1);
    c.draw_text(ov_x + 7, ov_y + 13, &eq_line2, INK_MUTED, 1);

    // Plot softkeys
    let sk = |m: PlotMode, lbl: &'static str| {
        if mode == m { SoftKey::selected(lbl) } else { SoftKey::action(lbl) }
    };
    draw_softkey_bar(
        c,
        &[
            sk(PlotMode::Scatter, "SCAT"),
            sk(PlotMode::Linear, "ax+b"),
            sk(PlotMode::Quad, "ax²+"),
            SoftKey::action("CALC"),
            None,
            SoftKey::action("EXIT"),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::eval_with_x;
    use sh7305_core::HostWallClock;

    fn tap(os: &mut Cg50Os, key: KeyId) {
        os.set_key(key, true);
        os.set_key(key, false);
        os.step_frame();
    }

    #[test]
    fn casio_quartiles_and_mse_calculations() {
        assert_eq!(compute_casio_quartiles(&[]), None);
        assert_eq!(compute_casio_quartiles(&[42.0]), Some((42.0, 42.0, 42.0)));
        assert_eq!(compute_casio_quartiles(&[1.0, 2.0, 3.0, 4.0, 5.0]), Some((1.5, 3.0, 4.5)));
        assert_eq!(compute_casio_quartiles(&[8.0, 2.0, 6.0, 4.0]), Some((3.0, 5.0, 7.0)));
        assert_eq!(compute_casio_quartiles(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]), Some((2.0, 3.5, 5.0)));

        let xs = [1.0, 2.0, 3.0, 4.0, 5.0];
        let ys = [2.1, 3.9, 6.2, 7.8, 10.1];
        let lr = compute_linear_reg(&xs, &ys).unwrap();
        let lin_mse = compute_lin_mse(&xs, &ys, lr.a, lr.b);
        assert!((lin_mse - 0.107 / 3.0).abs() < 1e-9);

        let qr = compute_quad_reg(&xs, &ys).unwrap();
        let quad_mse = compute_quad_mse(&xs, &ys, qr.a, qr.b, qr.c);
        assert!((quad_mse - 0.050285714285714).abs() < 1e-9);
        assert_eq!(compute_lin_mse(&[1.0, 2.0], &[3.0, 5.0], 2.0, 1.0), 0.0);
        assert_eq!(compute_quad_mse(&[1.0, 2.0, 3.0], &[1.0, 4.0, 9.0], 1.0, 0.0, 0.0), 0.0);
    }

    #[test]
    fn sheet_editing_negative_decimal_del_clr_and_reg_draw_flow() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key2); // Open Statistics

        // Enter -3.75 into List 1[1] using NEG and DOT, then EXE
        for k in [KeyId::Neg, KeyId::Key3, KeyId::Dot, KeyId::Key7, KeyId::Key5, KeyId::Exe] {
            tap(&mut os, k);
        }
        assert!((os.stats.lists[0][0] - (-3.75)).abs() < 1e-12);
        assert_eq!(os.stats.row, 1);

        // Hardware DEL removes List 1[2] (value 2.0)
        tap(&mut os, KeyId::Del);
        assert_eq!(os.stats.lists[0].len(), 4);
        assert!((os.stats.lists[0][1] - 3.0).abs() < 1e-12);

        // QuadReg -> F5 COPY -> F6 DRAW -> Plot in Quad mode
        tap(&mut os, KeyId::F4);
        assert_eq!(os.stats.view, StatsView::QuadReg);
        tap(&mut os, KeyId::F5);
        assert!(eval_with_x(&os.ctx.y_funcs[0], 2.0, &os.ctx).is_ok());
        tap(&mut os, KeyId::F6);
        assert_eq!(os.stats.view, StatsView::Plot);
        assert_eq!(get_plot_mode(&os), PlotMode::Quad);

        // F6 EXIT returns cleanly to Sheet; F6 CLR clears List 1
        tap(&mut os, KeyId::F6);
        assert_eq!(os.stats.view, StatsView::Sheet);
        tap(&mut os, KeyId::F6);
        assert!(os.stats.lists[0].is_empty());
        assert_eq!(os.stats.row, 0);
    }
}
