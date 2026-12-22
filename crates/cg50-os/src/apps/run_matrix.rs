use sh7305_core::KeyId;

use crate::display::*;
use crate::math::{
    eval_expr, eval_readonly, exact_real_math, exact_root_from_f64, format_f64,
    format_rational_math, format_value, DisplayFormat, Matrix, Rational, Value,
};
use crate::os::frac_edit::{self, F_BAR, F_CLOSE, F_OPEN, F_WHOLE};
use crate::os::key_input::key_to_token;
use crate::os::state::{HistoryEntry, RunBank};
use crate::os::Cg50Os;

const INPUT_BAND_H: i32 = 28;
const INPUT_BOTTOM_Y: i32 = SOFTKEY_Y - INPUT_BAND_H - 2;
const HIST_TOP_Y: i32 = BODY_Y + 2;
const MAX_HIST_H: i32 = INPUT_BOTTOM_Y - HIST_TOP_Y - 2;
const MAT_ROW_H: i32 = 14;

/// Separates postfix `⁻¹` from preceding identifiers (e.g. `Mat A⁻¹`, `Ans⁻¹`, `X⁻¹`)
/// without breaking inverse trig names (`sin⁻¹`, `cos⁻¹`, `tan⁻¹`), since the lexer
/// absorbs `⁻`/`¹` into identifier tokens.
fn normalize_eval_expr(expr: &str) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len() + 4);
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '⁻' && i + 1 < chars.len() && chars[i + 1] == '¹' {
            let is_inv_trig = out.ends_with("sin")
                || out.ends_with("cos")
                || out.ends_with("tan")
                || out.ends_with("SIN")
                || out.ends_with("COS")
                || out.ends_with("TAN");
            if !is_inv_trig && out.chars().last().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                out.push(' ');
            }
            out.push('⁻');
            out.push('¹');
            i += 2;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn handle_run_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.run.bank == RunBank::MatEdit {
        handle_mat_edit(os, key, shift, alpha);
        return;
    }
    match key {
        KeyId::Optn => {
            os.run.bank = RunBank::Optn1;
            return;
        }
        KeyId::Vars => {
            os.run.bank = RunBank::Vars;
            return;
        }
        KeyId::Exit => {
            if os.run.bank != RunBank::Home {
                os.run.bank = RunBank::Home;
            } else {
                os.run.hist_cursor = None;
            }
            return;
        }
        KeyId::AcOn => {
            os.run.input.clear();
            os.run.hist_cursor = None;
            return;
        }
        KeyId::Del => {
            frac_edit::backspace_math(&mut os.run.input);
            return;
        }
        KeyId::Left => {
            os.run.input.move_left();
            return;
        }
        KeyId::Right => {
            os.run.input.move_right();
            return;
        }
        KeyId::Frac if !alpha && os.setup.math_io => {
            frac_edit::insert_fraction(&mut os.run.input, shift);
            return;
        }
        KeyId::Up => {
            if frac_edit::move_up(&mut os.run.input) {
                return;
            }
            if !os.run.history.is_empty() {
                let idx = os
                    .run
                    .hist_cursor
                    .map(|i| i.saturating_sub(1))
                    .unwrap_or(os.run.history.len() - 1);
                os.run.hist_cursor = Some(idx);
                os.run.input.set(&os.run.history[idx].expr);
            }
            return;
        }
        KeyId::Down => {
            if frac_edit::move_down(&mut os.run.input) {
                return;
            }
            if let Some(i) = os.run.hist_cursor {
                if i + 1 < os.run.history.len() {
                    os.run.hist_cursor = Some(i + 1);
                    os.run.input.set(&os.run.history[i + 1].expr);
                } else {
                    os.run.hist_cursor = None;
                    os.run.input.clear();
                }
            }
            return;
        }
        KeyId::Sd if !alpha => {
            let target = match os.run.hist_cursor {
                Some(idx) if idx < os.run.history.len() => os.run.history.get_mut(idx),
                _ => os.run.history.last_mut(),
            };
            if let Some(entry) = target {
                if shift {
                    let cur = entry.mixed_override.unwrap_or(os.setup.mixed_frac);
                    entry.mixed_override = Some(!cur);
                    entry.force_decimal = false;
                } else {
                    entry.force_decimal = !entry.force_decimal;
                }
            }
            return;
        }
        KeyId::Exe => {
            let expr = os.run.input.buf.trim().to_string();
            if !expr.is_empty() {
                os.sync_ctx_from_setup();
                let eval_input = normalize_eval_expr(&expr);
                let res = eval_expr(&eval_input, &mut os.ctx).map_err(|e| e.to_string());
                os.run.history.push(HistoryEntry {
                    expr,
                    result: res,
                    force_decimal: false,
                    mixed_override: None,
                });
                if os.run.history.len() > 48 {
                    os.run.history.remove(0);
                }
                os.run.input.clear();
                os.run.hist_cursor = None;
            }
            return;
        }
        KeyId::F1 | KeyId::F2 | KeyId::F3 | KeyId::F4 | KeyId::F5 | KeyId::F6 => {
            handle_run_fn(os, key);
            return;
        }
        _ => {}
    }
    if let Some(tok) = key_to_token(key, shift, alpha) {
        if os.run.input.buf.is_empty()
            && key != KeyId::Neg
            && matches!(tok, "+" | "-" | "×" | "÷" | "^" | "²" | "⁻¹" | "→")
            && !os.run.history.is_empty()
        {
            os.run.input.insert_str("Ans");
        }
        os.run.input.insert_str(tok);
    }
}

fn handle_run_fn(os: &mut Cg50Os, key: KeyId) {
    let f = match key {
        KeyId::F1 => 0,
        KeyId::F2 => 1,
        KeyId::F3 => 2,
        KeyId::F4 => 3,
        KeyId::F5 => 4,
        _ => 5,
    };
    match os.run.bank {
        RunBank::Home => match f {
            0 => {
                if !os.run.history.is_empty() {
                    if os.run.hist_cursor == Some(0) {
                        os.run.hist_cursor = None;
                        os.run.input.clear();
                    } else {
                        os.run.hist_cursor = Some(0);
                        os.run.input.set(&os.run.history[0].expr);
                    }
                }
            }
            1 => os.run.bank = RunBank::Del,
            2 => os.run.bank = RunBank::MatSelect,
            3 => os.run.bank = RunBank::Math,
            4 => os.run.bank = RunBank::Optn1,
            _ => os.run.bank = RunBank::Vars,
        },
        RunBank::Del => {
            if f == 0 {
                if !os.run.input.buf.is_empty() {
                    os.run.input.clear();
                    os.run.hist_cursor = None;
                } else if let Some(idx) = os.run.hist_cursor {
                    if idx < os.run.history.len() {
                        os.run.history.remove(idx);
                    }
                    os.run.hist_cursor = None;
                } else {
                    os.run.history.pop();
                }
                os.run.bank = RunBank::Home;
            } else if f == 1 {
                os.run.history.clear();
                os.run.input.clear();
                os.run.hist_cursor = None;
                os.run.bank = RunBank::Home;
            }
        }
        RunBank::Math => {
            let tok = match f {
                0 => "d/dx(",
                1 => "∫(",
                2 => "logab(",
                3 => "Abs(",
                4 => "Mat ",
                _ => "nroot(",
            };
            os.run.input.insert_str(tok);
            os.run.bank = RunBank::Home;
        }
        RunBank::Optn1 => match f {
            0 => os.run.input.insert_str("det(Mat A)"),
            1 => os.run.input.insert_str("trn(Mat A)"),
            2 => os.run.input.insert_str("i"),
            3 => os.run.input.insert_str("d/dx("),
            4 => os.run.input.insert_str("∫("),
            _ => os.run.bank = RunBank::Optn2,
        },
        RunBank::Optn2 => match f {
            0 => os.run.input.insert_str("sinh("),
            1 => os.run.input.insert_str("nPr("),
            2 => os.run.input.insert_str("nCr("),
            3 => {
                if os.run.input.buf.is_empty() && !os.run.history.is_empty() {
                    os.run.input.insert_str("Ans");
                }
                os.run.input.insert_str("!");
            }
            4 => os.run.input.insert_str("Abs("),
            _ => os.run.bank = RunBank::Optn1,
        },
        RunBank::Vars => {
            if f < 6 {
                os.run.input.insert_str(&format!("Y{}(", f + 1));
            }
            os.run.bank = RunBank::Home;
        }
        RunBank::MatSelect => {
            if f < 3 {
                os.run.mat_idx = f;
                os.run.mat_r = 0;
                os.run.mat_c = 0;
                os.run.mat_editing = false;
                os.run.mat_edit.clear();
                os.run.bank = RunBank::MatEdit;
            } else if f == 3 {
                os.run.input.insert_str("Mat A");
                os.run.bank = RunBank::Home;
            } else if f == 4 {
                os.run.input.insert_str("Mat B");
                os.run.bank = RunBank::Home;
            } else {
                os.run.input.insert_str("Mat C");
                os.run.bank = RunBank::Home;
            }
        }
        RunBank::MatEdit => {}
    }
}

fn commit_mat_cell(os: &mut Cg50Os) {
    if !os.run.mat_editing {
        return;
    }
    let trimmed = os.run.mat_edit.buf.trim().to_string();
    os.run.mat_editing = false;
    os.run.mat_edit.clear();
    if trimmed.is_empty() {
        return;
    }
    os.sync_ctx_from_setup();
    let parsed = eval_readonly(&normalize_eval_expr(&trimmed), &os.ctx)
        .ok()
        .and_then(|v| match v {
            Value::Exact(r) => Some(r.to_f64()),
            Value::Real(x) => Some(x),
            Value::Complex(re, im) if im.abs() < 1e-12 => Some(re),
            _ => None,
        })
        .or_else(|| trimmed.parse::<f64>().ok());
    if let Some(v) = parsed.filter(|x| x.is_finite()) {
        let idx = os.run.mat_idx.min(os.ctx.matrices.len() - 1);
        let m = &mut os.ctx.matrices[idx];
        if os.run.mat_r < m.rows && os.run.mat_c < m.cols {
            m.set(os.run.mat_r, os.run.mat_c, v);
        }
    }
}

fn resize_matrix_preserve(m: &mut Matrix, rows: usize, cols: usize) {
    let mut next = Matrix::zeros(rows, cols);
    for r in 0..m.rows.min(rows) {
        for c in 0..m.cols.min(cols) {
            next.set(r, c, m.get(r, c));
        }
    }
    *m = next;
}

fn handle_mat_edit(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let idx = os.run.mat_idx.min(os.ctx.matrices.len() - 1);
    let rows = os.ctx.matrices[idx].rows.max(1);
    let cols = os.ctx.matrices[idx].cols.max(1);
    os.run.mat_r = os.run.mat_r.min(rows - 1);
    os.run.mat_c = os.run.mat_c.min(cols - 1);

    match key {
        KeyId::Exit => {
            if os.run.mat_editing {
                os.run.mat_editing = false;
                os.run.mat_edit.clear();
            } else {
                os.run.bank = RunBank::Home;
            }
        }
        KeyId::AcOn => {
            os.run.mat_editing = false;
            os.run.mat_edit.clear();
        }
        KeyId::Up => {
            commit_mat_cell(os);
            os.run.mat_r = (os.run.mat_r + rows - 1) % rows;
        }
        KeyId::Down => {
            commit_mat_cell(os);
            os.run.mat_r = (os.run.mat_r + 1) % rows;
        }
        KeyId::Left => {
            commit_mat_cell(os);
            os.run.mat_c = (os.run.mat_c + cols - 1) % cols;
        }
        KeyId::Right => {
            commit_mat_cell(os);
            os.run.mat_c = (os.run.mat_c + 1) % cols;
        }
        KeyId::F1 => {
            commit_mat_cell(os);
            resize_matrix_preserve(&mut os.ctx.matrices[idx], 2, 2);
            os.run.mat_r = os.run.mat_r.min(1);
            os.run.mat_c = os.run.mat_c.min(1);
        }
        KeyId::F2 => {
            commit_mat_cell(os);
            resize_matrix_preserve(&mut os.ctx.matrices[idx], 3, 3);
            os.run.mat_r = os.run.mat_r.min(2);
            os.run.mat_c = os.run.mat_c.min(2);
        }
        KeyId::F3 => {
            os.run.mat_editing = false;
            os.run.mat_edit.clear();
            let m = &mut os.ctx.matrices[idx];
            for r in 0..m.rows {
                for c in 0..m.cols {
                    m.set(r, c, if r == c { 1.0 } else { 0.0 });
                }
            }
        }
        KeyId::F4 => {
            os.run.mat_editing = false;
            os.run.mat_edit.clear();
            os.ctx.matrices[idx] = Matrix::zeros(rows, cols);
            os.run.mat_r = 0;
            os.run.mat_c = 0;
        }
        KeyId::F5 => {
            commit_mat_cell(os);
            os.run.mat_idx = (idx + 1) % 3;
            os.run.mat_r = 0;
            os.run.mat_c = 0;
        }
        KeyId::F6 => {
            commit_mat_cell(os);
            os.run.bank = RunBank::Home;
        }
        KeyId::Del => {
            if os.run.mat_editing {
                os.run.mat_edit.backspace();
            } else {
                os.ctx.matrices[idx].set(os.run.mat_r, os.run.mat_c, 0.0);
            }
        }
        KeyId::Exe => {
            if os.run.mat_editing {
                commit_mat_cell(os);
                os.run.mat_c = (os.run.mat_c + 1) % cols;
                if os.run.mat_c == 0 {
                    os.run.mat_r = (os.run.mat_r + 1) % rows;
                }
            } else {
                os.run.mat_edit.clear();
                os.run.mat_editing = true;
            }
        }
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                if !os.run.mat_editing {
                    os.run.mat_edit.clear();
                    os.run.mat_editing = true;
                }
                os.run.mat_edit.insert_str(tok);
            }
        }
    }
}

fn exact_math_for_value(
    v: &Value,
    mixed: bool,
    force_decimal: bool,
    math_io: bool,
    fmt: DisplayFormat,
) -> Option<String> {
    if !math_io || force_decimal {
        return None;
    }
    match v {
        Value::Exact(r) if r.den > 1 => Some(format_rational_math(*r, mixed)),
        Value::Real(x) => {
            let m = exact_real_math(*x, mixed)?;
            if m.contains(F_OPEN) || m.contains('√') || m.contains('π') {
                Some(m)
            } else {
                None
            }
        }
        Value::Complex(re, im) => {
            if im.abs() <= 1e-10 {
                let m = exact_real_math(*re, mixed)?;
                if m.contains(F_OPEN) || m.contains('√') || m.contains('π') {
                    Some(m)
                } else {
                    None
                }
            } else {
                let er = exact_root_from_f64(*re, *im, mixed, fmt);
                if er.math_str != er.dec_str {
                    Some(er.math_str)
                } else {
                    None
                }
            }
        }
        _ => None,
    }
}

fn math_expr_to_line(expr: &str) -> String {
    let mut out = String::with_capacity(expr.len());
    for ch in expr.chars() {
        match ch {
            F_OPEN | F_CLOSE => {}
            F_WHOLE | F_BAR => out.push('⌟'),
            other => out.push(other),
        }
    }
    out
}

fn format_matrix_cell(
    v: f64,
    mixed: bool,
    force_decimal: bool,
    math_io: bool,
    fmt: DisplayFormat,
) -> String {
    if !v.is_finite() {
        return "Err".into();
    }
    let v = if v.abs() < 1e-12 { 0.0 } else { v };
    if math_io && !force_decimal {
        if let Some(r) = Rational::from_f64_approx(v, 200) {
            if r.den > 1 && r.den <= 99 {
                if mixed && r.num.abs() > r.den {
                    return format!("{}⌟{}⌟{}", r.num / r.den, (r.num % r.den).abs(), r.den);
                }
                return format!("{}/{}", r.num, r.den);
            }
        }
        if let Some(m) = exact_real_math(v, mixed) {
            if !m.contains(F_OPEN) && (m.contains('√') || m.contains('π')) && m.chars().count() <= 8
            {
                return m;
            }
        }
    }
    format_f64(v, fmt)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    if max_chars <= 2 {
        return s.chars().take(max_chars).collect();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('▸');
    out
}

fn entry_expr_height(os: &Cg50Os, expr: &str) -> i32 {
    if os.setup.math_io && has_math_frac(expr) {
        23
    } else {
        12
    }
}

fn entry_height(os: &Cg50Os, entry: &HistoryEntry) -> i32 {
    let eh = entry_expr_height(os, &entry.expr);
    let rh = match &entry.result {
        Ok(Value::Matrix(m)) => {
            let rows = m.rows.clamp(1, 3) as i32;
            rows * MAT_ROW_H + 12
        }
        Ok(v) => {
            let mixed = entry.mixed_override.unwrap_or(os.setup.mixed_frac);
            if let Some(m_str) =
                exact_math_for_value(v, mixed, entry.force_decimal, os.setup.math_io, os.setup.display_fmt)
            {
                if has_math_frac(&m_str) {
                    25
                } else {
                    22
                }
            } else {
                let s = format_value(v, mixed, entry.force_decimal, os.setup.display_fmt);
                if Canvas::measure_text(&s, 2) <= 356 {
                    22
                } else {
                    17
                }
            }
        }
        Err(_) => 17,
    };
    eh + rh
}

fn compute_history_window(heights: &[i32], hist_cursor: Option<usize>) -> (usize, usize) {
    let n = heights.len();
    if n == 0 {
        return (0, 0);
    }
    match hist_cursor {
        None => {
            let mut start = n - 1;
            let mut used = heights[start];
            while start > 0 && used + heights[start - 1] <= MAX_HIST_H {
                start -= 1;
                used += heights[start];
            }
            (start, n - 1)
        }
        Some(sel) => {
            let sel = sel.min(n - 1);
            let mut start = sel;
            let mut end = sel;
            let mut used = heights[sel];
            if start > 0 && used + heights[start - 1] <= MAX_HIST_H {
                start -= 1;
                used += heights[start];
            }
            while end + 1 < n && used + heights[end + 1] <= MAX_HIST_H {
                end += 1;
                used += heights[end];
            }
            while start > 0 && used + heights[start - 1] <= MAX_HIST_H {
                start -= 1;
                used += heights[start];
            }
            (start, end)
        }
    }
}

fn draw_matrix_result(
    c: &mut Canvas,
    right_x: i32,
    top_y: i32,
    m: &Matrix,
    mixed: bool,
    force_decimal: bool,
    math_io: bool,
    fmt: DisplayFormat,
) {
    let rows = m.rows.clamp(1, 3);
    let cols = m.cols.clamp(1, 4);
    let mut cells: Vec<Vec<String>> = (0..rows)
        .map(|r| {
            (0..cols)
                .map(|col| format_matrix_cell(m.get(r, col), mixed, force_decimal, math_io, fmt))
                .collect()
        })
        .collect();

    let col_gap = 14;
    let inner_pad = 6;
    let bracket_pad = 4;
    let compute_widths = |grid: &[Vec<String>]| -> (Vec<i32>, i32) {
        let mut ws = vec![8i32; cols];
        for row in grid {
            for (ci, s) in row.iter().enumerate() {
                ws[ci] = ws[ci].max(Canvas::measure_text(s, 1));
            }
        }
        let total = bracket_pad * 2
            + inner_pad * 2
            + ws.iter().sum::<i32>()
            + col_gap * ((cols as i32) - 1);
        (ws, total)
    };

    let (mut col_w, mut total_w) = compute_widths(&cells);
    if total_w > 356 {
        let max_cell_w = ((356 - bracket_pad * 2 - inner_pad * 2 - col_gap * ((cols as i32) - 1))
            / (cols as i32))
            .max(21);
        let max_chars = (max_cell_w / 7).max(3) as usize;
        for row in &mut cells {
            for s in row.iter_mut() {
                *s = truncate_chars(s, max_chars);
            }
        }
        let recomputed = compute_widths(&cells);
        col_w = recomputed.0;
        total_w = recomputed.1;
    }

    let mh = (rows as i32) * MAT_ROW_H + 6;
    let lx = (right_x - total_w).max(10);
    let rx = lx + total_w - 2;

    // Authentic Casio crisp 2px square brackets
    c.fill_rect(lx, top_y, 2, mh, BLACK);
    c.fill_rect(lx, top_y, 6, 2, BLACK);
    c.fill_rect(lx, top_y + mh - 2, 6, 2, BLACK);

    c.fill_rect(rx, top_y, 2, mh, BLACK);
    c.fill_rect(rx - 4, top_y, 6, 2, BLACK);
    c.fill_rect(rx - 4, top_y + mh - 2, 6, 2, BLACK);

    for (r, row) in cells.iter().enumerate() {
        let ry = top_y + 4 + (r as i32) * MAT_ROW_H + 1;
        let mut cx = lx + bracket_pad + inner_pad;
        for (ci, txt) in row.iter().enumerate() {
            let cell_right = cx + col_w[ci];
            if txt.contains('√') {
                draw_math_right(c, cell_right, ry + 4, txt, 1, BLACK);
            } else {
                c.draw_text_right(cell_right, ry, txt, BLACK, 1);
            }
            cx += col_w[ci] + col_gap;
        }
    }
}

fn render_mat_edit(os: &Cg50Os, c: &mut Canvas) {
    let idx = os.run.mat_idx.min(os.ctx.matrices.len() - 1);
    let m = &os.ctx.matrices[idx];
    let name = (b'A' + idx as u8) as char;
    let cur_r = os.run.mat_r.min(m.rows.saturating_sub(1));
    let cur_c = os.run.mat_c.min(m.cols.saturating_sub(1));

    // Authentic Casio top header bar
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, &format!("Mat {}", name), CASIO_BLUE_DARK, 1);
    c.draw_text(58, BODY_Y + 6, &format!("{}×{}", m.rows, m.cols), INK_MUTED, 1);
    c.draw_text_right(
        374,
        BODY_Y + 6,
        &format!("[{},{}]", cur_r + 1, cur_c + 1),
        CASIO_BLUE_DARK,
        1,
    );

    // Crisp Casio bordered spreadsheet matrix editor
    let x0 = 10;
    let y0 = BODY_Y + 25;
    let rh_w = 28;
    let ch_h = 18;
    let rh = 24;
    let cols = m.cols.clamp(1, 3);
    let rows = m.rows.clamp(1, 3);
    let cw = 336 / (cols as i32);
    let tw = rh_w + cw * (cols as i32);
    let th = ch_h + rh * (rows as i32);

    // Corner cell
    c.fill_rect(x0 + 1, y0 + 1, rh_w - 1, ch_h - 1, ROW_ALT);
    c.draw_text_centered(x0 + rh_w / 2, y0 + 5, &name.to_string(), CASIO_BLUE_DARK, 1);

    // Column headers
    for col in 0..cols {
        let cx = x0 + rh_w + (col as i32) * cw;
        let active_col = col == cur_c;
        c.fill_rect(
            cx + 1,
            y0 + 1,
            cw - 1,
            ch_h - 1,
            if active_col { CASIO_BLUE_LIGHT } else { ROW_ALT },
        );
        c.draw_text_centered(
            cx + cw / 2,
            y0 + 5,
            &(col + 1).to_string(),
            if active_col { CASIO_BLUE_DARK } else { INK_MUTED },
            1,
        );
        c.fill_rect(cx, y0, 1, th, if col == 0 { SOFTKEY_BORDER } else { CARD_BORDER });
    }

    // Rows + cells
    let max_cell_chars = ((cw - 10) / 7).max(4) as usize;
    for r in 0..rows {
        let ry = y0 + ch_h + (r as i32) * rh;
        let active_row = r == cur_r;
        c.fill_rect(
            x0 + 1,
            ry + 1,
            rh_w - 1,
            rh - 1,
            if active_row { CASIO_BLUE_LIGHT } else { ROW_ALT },
        );
        c.draw_text_centered(
            x0 + rh_w / 2,
            ry + 8,
            &(r + 1).to_string(),
            if active_row { CASIO_BLUE_DARK } else { INK_MUTED },
            1,
        );

        for col in 0..cols {
            let cx = x0 + rh_w + (col as i32) * cw;
            let sel = r == cur_r && col == cur_c;
            let bg = if sel {
                if os.run.mat_editing { CASIO_BLUE } else { CASIO_BLUE_DARK }
            } else {
                WHITE
            };
            c.fill_rect(cx + 1, ry + 1, cw - 1, rh - 1, bg);
            let raw_txt = if sel && os.run.mat_editing {
                format!("{}_", os.run.mat_edit.buf)
            } else {
                format_matrix_cell(
                    m.get(r, col),
                    os.setup.mixed_frac,
                    false,
                    os.setup.math_io,
                    os.setup.display_fmt,
                )
            };
            let cell_txt = truncate_chars(&raw_txt, max_cell_chars);
            c.draw_text_right(
                cx + cw - 5,
                ry + 8,
                &cell_txt,
                if sel { WHITE } else { BLACK },
                1,
            );
        }
        c.fill_rect(x0, ry, tw, 1, if r == 0 { SOFTKEY_BORDER } else { CARD_BORDER });
    }

    // Crisp outer border (zero missing 1px edges)
    c.stroke_rect(x0, y0, tw + 1, th + 1, SOFTKEY_BORDER);

    // Authentic Casio bottom cell readout bar
    let by = SOFTKEY_Y - 40;
    c.fill_rect(6, by, 372, 38, WHITE);
    c.stroke_rect(6, by, 372, 38, SOFTKEY_BORDER);
    c.fill_rect(6, by, 372, 2, CASIO_BLUE);
    c.draw_text(
        12,
        by + 6,
        &format!("Mat {}[{},{}]", name, cur_r + 1, cur_c + 1),
        CASIO_BLUE_DARK,
        1,
    );
    if os.run.mat_editing {
        c.draw_text(12, by + 22, "EDIT", INK_MUTED, 1);
        let edit_s = &os.run.mat_edit.buf;
        let blink = (os.frame_counter / 24) % 2 == 0;
        let scale = if Canvas::measure_text(edit_s, 2) <= 246 { 2 } else { 1 };
        let ty = if scale == 2 { by + 11 } else { by + 15 };
        let rx = 366;
        c.draw_text_right(rx, ty, edit_s, BLACK, scale);
        if blink {
            c.fill_rect(rx + 2, ty - 1, 2, if scale == 2 { 17 } else { 10 }, CASIO_BLUE_DARK);
        }
    } else {
        let val = m.get(cur_r, cur_c);
        let exact_opt = if os.setup.math_io {
            exact_real_math(val, os.setup.mixed_frac)
                .filter(|s| s.contains(F_OPEN) || s.contains('√') || s.contains('π'))
        } else {
            None
        };
        if let Some(m_str) = exact_opt {
            draw_math_right(c, 370, by + 20, &m_str, 2, BLACK);
        } else {
            let dec = format_f64(val, os.setup.display_fmt);
            let scale = if Canvas::measure_text(&dec, 2) <= 254 { 2 } else { 1 };
            let ty = if scale == 2 { by + 12 } else { by + 15 };
            c.draw_text_right(370, ty, &dec, BLACK, scale);
        }
    }

    let next_mat = match idx {
        0 => "MatB",
        1 => "MatC",
        _ => "MatA",
    };
    draw_softkey_bar(
        c,
        &[
            if m.rows == 2 && m.cols == 2 {
                SoftKey::selected("2×2")
            } else {
                SoftKey::action("2×2")
            },
            if m.rows == 3 && m.cols == 3 {
                SoftKey::selected("3×3")
            } else {
                SoftKey::action("3×3")
            },
            SoftKey::action("IDN"),
            SoftKey::action("CLR"),
            SoftKey::folder(next_mat),
            SoftKey::action("EXIT"),
        ],
    );
}

pub fn render_run_matrix(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    if os.run.bank == RunBank::MatEdit {
        render_mat_edit(os, c);
        return;
    }

    let heights: Vec<i32> = os.run.history.iter().map(|e| entry_height(os, e)).collect();
    let (start, end) = compute_history_window(&heights, os.run.hist_cursor);
    let mut y = HIST_TOP_Y;

    if !os.run.history.is_empty() {
        for idx in start..=end {
            let entry = &os.run.history[idx];
            let eh = heights[idx];
            let selected = os.run.hist_cursor == Some(idx);
            let row_bg = if selected { CASIO_BLUE_LIGHT } else { WHITE };

            if selected {
                c.fill_rect(3, y, 372, eh - 1, CASIO_BLUE_LIGHT);
                c.fill_rect(3, y, 3, eh - 1, CASIO_BLUE);
            }

            // Left-aligned expression (2D stacked fractions & radical bars when Math I/O is on)
            let expr_has_frac = os.setup.math_io && has_math_frac(&entry.expr);
            let expr_h = entry_expr_height(os, &entry.expr);
            if expr_has_frac {
                draw_math_line(c, 10, y + 11, 358, &entry.expr, None, 1, BLACK, CASIO_BLUE);
                c.fill_rect(0, y, 9, expr_h, if selected { WHITE } else { row_bg });
                if selected {
                    c.fill_rect(3, y, 3, expr_h, CASIO_BLUE);
                    c.fill_rect(6, y, 3, expr_h, CASIO_BLUE_LIGHT);
                }
            } else if os.setup.math_io && entry.expr.contains('√') {
                draw_math_line(c, 10, y + 6, 358, &entry.expr, None, 1, BLACK, CASIO_BLUE);
            } else {
                let disp = if has_math_frac(&entry.expr) {
                    math_expr_to_line(&entry.expr)
                } else {
                    entry.expr.clone()
                };
                let disp = truncate_chars(&disp, 51);
                c.draw_text(10, y + 2, &disp, BLACK, 1);
            }

            // Right-aligned bold result (exact fraction / surd / pi / complex / bracketed matrix)
            let res_top = y + expr_h;
            match &entry.result {
                Ok(Value::Matrix(m)) => {
                    let mixed = entry.mixed_override.unwrap_or(os.setup.mixed_frac);
                    draw_matrix_result(
                        c,
                        372,
                        res_top + 1,
                        m,
                        mixed,
                        entry.force_decimal,
                        os.setup.math_io,
                        os.setup.display_fmt,
                    );
                }
                Ok(v) => {
                    let mixed = entry.mixed_override.unwrap_or(os.setup.mixed_frac);
                    if let Some(m_str) = exact_math_for_value(
                        v,
                        mixed,
                        entry.force_decimal,
                        os.setup.math_io,
                        os.setup.display_fmt,
                    ) {
                        let res_cy = if has_math_frac(&m_str) {
                            res_top + 11
                        } else {
                            res_top + 9
                        };
                        draw_math_right(c, 372, res_cy, &m_str, 2, BLACK);
                    } else {
                        let s = format_value(v, mixed, entry.force_decimal, os.setup.display_fmt);
                        if Canvas::measure_text(&s, 2) <= 356 {
                            c.draw_text_right(372, res_top + 1, &s, BLACK, 2);
                        } else {
                            c.draw_text_right(372, res_top + 3, &s, BLACK, 1);
                        }
                    }
                }
                Err(err) => {
                    c.draw_text_right(372, res_top + 3, err, CASIO_RED, 1);
                }
            }

            // Subtle Casio dotted rule separating history calculations
            if !selected {
                for dx in (8..374).step_by(4) {
                    c.fill_rect(dx, y + eh - 2, 2, 1, GRID_LIGHT);
                }
            }
            y += eh;
        }

        // Scroll arrows on the right margin when history overflows viewport
        if start > 0 {
            c.draw_text(376, BODY_Y + 2, "▲", CASIO_BLUE_DARK, 1);
        }
        if end + 1 < os.run.history.len() {
            c.draw_text(376, INPUT_BOTTOM_Y - 11, "▼", CASIO_BLUE_DARK, 1);
        }
    }

    // Active 2D Math input line: sits naturally below history (top-left when empty, anchored above softkeys when full)
    let scrolled = !os.run.history.is_empty() && (start > 0 || end + 1 < os.run.history.len());
    let iy = if os.run.history.is_empty() {
        BODY_Y + 4
    } else if scrolled {
        INPUT_BOTTOM_Y
    } else {
        (y + 2).min(INPUT_BOTTOM_Y)
    };

    c.fill_rect(0, iy, 384, INPUT_BAND_H, WHITE);
    if scrolled {
        c.fill_rect(4, iy - 1, 376, 1, CARD_BORDER);
    }

    let cur = if (os.frame_counter / 24) % 2 == 0 {
        Some(os.run.input.cursor)
    } else {
        None
    };
    draw_math_line(
        c,
        12,
        iy + INPUT_BAND_H / 2,
        360,
        &os.run.input.buf,
        cur,
        2,
        BLACK,
        CASIO_BLUE_DARK,
    );

    // Keep left margin spotless if long input scrolled horizontally
    c.fill_rect(0, iy, 10, INPUT_BAND_H, WHITE);
    let approx_w = Canvas::measure_text(&os.run.input.buf, 2);
    if approx_w > 360 && !has_math_frac(&os.run.input.buf) {
        c.draw_text(2, iy + 10, "◀", CASIO_BLUE, 1);
    }

    let sk = match os.run.bank {
        RunBank::Home => [
            SoftKey::action("JUMP"),
            SoftKey::folder("DEL"),
            SoftKey::folder("MAT"),
            SoftKey::folder("MATH"),
            SoftKey::folder("OPTN"),
            SoftKey::folder("VARS"),
        ],
        RunBank::Del => [
            SoftKey::action("DEL-L"),
            SoftKey::action("DEL-A"),
            None,
            None,
            None,
            None,
        ],
        RunBank::Math => [
            SoftKey::action("d/dx"),
            SoftKey::action("∫dx"),
            SoftKey::action("logab"),
            SoftKey::action("Abs"),
            SoftKey::action("Mat"),
            SoftKey::action("ˣ√"),
        ],
        RunBank::Optn1 => [
            SoftKey::action("Det"),
            SoftKey::action("Trn"),
            SoftKey::action("i"),
            SoftKey::action("d/dx"),
            SoftKey::action("∫dx"),
            SoftKey::folder("▸"),
        ],
        RunBank::Optn2 => [
            SoftKey::action("sinh"),
            SoftKey::action("nPr"),
            SoftKey::action("nCr"),
            SoftKey::action("x!"),
            SoftKey::action("Abs"),
            SoftKey::folder("▸"),
        ],
        RunBank::Vars => [
            SoftKey::action("Y1"),
            SoftKey::action("Y2"),
            SoftKey::action("Y3"),
            SoftKey::action("Y4"),
            SoftKey::action("Y5"),
            SoftKey::action("Y6"),
        ],
        RunBank::MatSelect => [
            SoftKey::folder("Ed A"),
            SoftKey::folder("Ed B"),
            SoftKey::folder("Ed C"),
            SoftKey::action("MatA"),
            SoftKey::action("MatB"),
            SoftKey::action("MatC"),
        ],
        RunBank::MatEdit => [None; 6],
    };
    draw_softkey_bar(c, &sk);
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

    fn open_run_matrix() -> Cg50Os {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key1);
        os
    }

    #[test]
    fn leading_operator_inserts_ans_but_neg_starts_negative() {
        let mut os = open_run_matrix();
        for k in [KeyId::Key5, KeyId::Exe] {
            tap(&mut os, k);
        }
        // Binary '+' on empty line inserts Ans+
        tap(&mut os, KeyId::Add);
        assert_eq!(os.run.input.buf, "Ans+");
        tap(&mut os, KeyId::Key3);
        tap(&mut os, KeyId::Exe);
        assert_eq!(os.run.history.len(), 2);
        assert_eq!(
            os.run.history[1].result,
            Ok(Value::Exact(Rational::from_int(8)))
        );

        // Unary NEG on empty line must NOT insert Ans-
        tap(&mut os, KeyId::Neg);
        assert_eq!(os.run.input.buf, "-");
        tap(&mut os, KeyId::Key4);
        tap(&mut os, KeyId::Exe);
        assert_eq!(
            os.run.history[2].result,
            Ok(Value::Exact(Rational::from_int(-4)))
        );
    }

    #[test]
    fn jump_up_down_and_sd_toggle_selected_entry() {
        let mut os = open_run_matrix();
        for k in [KeyId::Key7, KeyId::Frac, KeyId::Key4, KeyId::Exe] {
            tap(&mut os, k);
        }
        for k in [KeyId::Key2, KeyId::Add, KeyId::Key2, KeyId::Exe] {
            tap(&mut os, k);
        }
        assert_eq!(os.run.history.len(), 2);

        // F1 JUMP goes to top entry (0) and recalls expression
        tap(&mut os, KeyId::F1);
        assert_eq!(os.run.hist_cursor, Some(0));
        assert_eq!(os.run.input.buf, "⟦7⟨4⟧");

        // SHIFT+S<->D toggles ab/c <-> d/c on selected entry 0
        tap(&mut os, KeyId::Shift);
        tap(&mut os, KeyId::Sd);
        assert_eq!(os.run.history[0].mixed_override, Some(true));
        assert!(!os.run.history[0].force_decimal);

        // S<->D toggles decimal on selected entry 0
        tap(&mut os, KeyId::Sd);
        assert!(os.run.history[0].force_decimal);

        // F1 JUMP again returns to bottom
        tap(&mut os, KeyId::F1);
        assert_eq!(os.run.hist_cursor, None);
        assert!(os.run.input.buf.is_empty());
    }

    #[test]
    fn matrix_editor_and_bracketed_matrix_result_render() {
        let mut os = open_run_matrix();
        // F3 MAT -> F1 Ed A
        tap(&mut os, KeyId::F3);
        assert_eq!(os.run.bank, RunBank::MatSelect);
        tap(&mut os, KeyId::F1);
        assert_eq!(os.run.bank, RunBank::MatEdit);

        // Fill Mat A = [[4, 7], [2, 6]]
        for k in [
            KeyId::Key4, KeyId::Exe,
            KeyId::Key7, KeyId::Exe,
            KeyId::Key2, KeyId::Exe,
            KeyId::Key6, KeyId::Exe,
        ] {
            tap(&mut os, k);
        }
        assert_eq!(os.ctx.matrices[0].data, vec![4.0, 7.0, 2.0, 6.0]);

        // F6 EXIT returns to Run-Matrix Home
        tap(&mut os, KeyId::F6);
        assert_eq!(os.run.bank, RunBank::Home);

        // Evaluate Mat A⁻¹ -> bracketed exact fraction matrix
        tap(&mut os, KeyId::F3);
        tap(&mut os, KeyId::F4); // Mat A
        tap(&mut os, KeyId::Shift);
        tap(&mut os, KeyId::RParen); // ⁻¹
        tap(&mut os, KeyId::Exe);

        assert_eq!(os.run.history.len(), 1);
        match &os.run.history[0].result {
            Ok(Value::Matrix(inv)) => {
                assert!((inv.get(0, 0) - 0.6).abs() < 1e-9);
                assert!((inv.get(0, 1) - (-0.7)).abs() < 1e-9);
                assert!((inv.get(1, 0) - (-0.2)).abs() < 1e-9);
                assert!((inv.get(1, 1) - 0.4).abs() < 1e-9);
            }
            other => panic!("expected inverse matrix, got {other:?}"),
        }

        // Verify bracket pixels are rendered cleanly on white sheet
        let mut canvas = Canvas::new();
        render_run_matrix(&os, &mut canvas);
        let dark_px = (BODY_Y..SOFTKEY_Y)
            .flat_map(|py| (200..375).map(move |px| (px, py)))
            .filter(|&(px, py)| {
                let off = ((py as usize) * 384 + (px as usize)) * 4;
                canvas.pixels[off] < 60
            })
            .count();
        assert!(dark_px > 120, "expected bracketed matrix pixels, got {dark_px}");
    }

    #[test]
    fn normalize_eval_expr_preserves_inv_trig_and_fixes_postfix_inv() {
        assert_eq!(normalize_eval_expr("Mat A⁻¹"), "Mat A ⁻¹");
        assert_eq!(normalize_eval_expr("Ans⁻¹+2"), "Ans ⁻¹+2");
        assert_eq!(normalize_eval_expr("sin⁻¹(0.5)"), "sin⁻¹(0.5)");
        assert_eq!(normalize_eval_expr("cos⁻¹(0)"), "cos⁻¹(0)");
        assert_eq!(normalize_eval_expr("tan⁻¹(1)"), "tan⁻¹(1)");
    }
}
