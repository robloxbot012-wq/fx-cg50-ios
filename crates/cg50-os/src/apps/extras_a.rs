use sh7305_core::KeyId;

use crate::display::*;
use crate::math::{eval_readonly, format_f64, ops::val_as_real, DisplayFormat};
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

const ROWS: usize = 8;
const COLS: usize = 4;
const VISIBLE_ROWS: usize = 6;

const ROW_HDR_W: i32 = 24;
const COL_W: i32 = 90;
const HDR_H: i32 = 20;
const ROW_H: i32 = 20;
const GRID_BOT: i32 = BODY_Y + HDR_H + (VISIBLE_ROWS as i32) * ROW_H; // 164
const FORMULA_Y: i32 = GRID_BOT;
const FORMULA_H: i32 = SOFTKEY_Y - FORMULA_Y; // 28
const MAX_CELL_CHARS: usize = 11;
const MAX_BAR_CHARS: usize = 45;

#[derive(Debug, Clone, Copy, PartialEq)]
enum CellVal {
    Empty,
    Num(f64),
    Text,
    Err(&'static str),
}

fn col_char(c: usize) -> char {
    (b'A' + (c as u8)) as char
}

fn eval_cell(os: &Cg50Os, r: usize, c: usize) -> CellVal {
    eval_cell_inner(os, r, c, 0)
}

fn eval_cell_inner(os: &Cg50Os, r: usize, c: usize, visited: u32) -> CellVal {
    if r >= ROWS || c >= COLS {
        return CellVal::Err("Ref ERR");
    }
    let bit = 1u32 << (r * COLS + c);
    if (visited & bit) != 0 {
        return CellVal::Err("Circ ERR");
    }
    let raw = os.extras.sheet_cells[r][c].trim();
    if raw.is_empty() {
        return CellVal::Empty;
    }
    if let Some(formula) = raw.strip_prefix('=') {
        let f = formula.trim();
        if f.is_empty() {
            return CellVal::Err("Syn ERR");
        }
        return match eval_formula_expr(os, f, visited | bit) {
            Ok(v) => CellVal::Num(v),
            Err(e) => CellVal::Err(e),
        };
    }
    if raw.starts_with('"') {
        return CellVal::Text;
    }
    if let Ok(v) = raw.parse::<f64>() {
        return if v.is_finite() {
            CellVal::Num(normalize_zero(v))
        } else {
            CellVal::Err("Ma ERR")
        };
    }
    if looks_numeric_expr(raw) {
        if let Ok(val) = eval_readonly(raw, &os.ctx) {
            if let Ok(v) = val_as_real(&val) {
                return if v.is_finite() {
                    CellVal::Num(normalize_zero(v))
                } else {
                    CellVal::Err("Ma ERR")
                };
            }
        }
    }
    CellVal::Text
}

fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn looks_numeric_expr(s: &str) -> bool {
    if matches!(s, "π" | "pi" | "e" | "Ans" | "ans") {
        return true;
    }
    s.chars().any(|ch| {
        ch.is_ascii_digit()
            || matches!(
                ch,
                '+' | '-' | '−' | '*' | '×' | '/' | '÷' | '^' | '(' | ')' | '√' | '∛' | '⌟' | '²' | '³' | 'π' | '!'
            )
    })
}

fn map_eval_err(e: &'static str) -> &'static str {
    match e {
        "Ma ERROR" | "Math ERROR" | "Non-Real ERROR" => "Ma ERR",
        "Argument ERROR" => "Arg ERR",
        _ => "Syn ERR",
    }
}

fn eval_formula_expr(os: &Cg50Os, expr: &str, visited: u32) -> Result<f64, &'static str> {
    let agg_expanded = expand_aggregates(os, expr, visited)?;
    let ref_expanded = expand_cell_refs(os, &agg_expanded, visited)?;
    let val = eval_readonly(&ref_expanded, &os.ctx).map_err(map_eval_err)?;
    let num = val_as_real(&val).map_err(map_eval_err)?;
    if !num.is_finite() {
        return Err("Ma ERR");
    }
    Ok(normalize_zero(num))
}

fn is_agg_func(ident: &str) -> bool {
    matches!(
        ident.to_ascii_uppercase().as_str(),
        "SUM" | "CELLSUM" | "MEAN" | "AVG" | "AVERAGE" | "CELLMEAN" | "MIN" | "CELLMIN" | "MAX" | "CELLMAX" | "COUNT" | "MED" | "MEDIAN"
    )
}

fn eval_aggregate(ident: &str, vals: &[f64]) -> Result<f64, &'static str> {
    match ident.to_ascii_uppercase().as_str() {
        "SUM" | "CELLSUM" => Ok(vals.iter().sum::<f64>()),
        "MEAN" | "AVG" | "AVERAGE" | "CELLMEAN" => {
            if vals.is_empty() {
                Err("Ma ERR")
            } else {
                Ok(vals.iter().sum::<f64>() / (vals.len() as f64))
            }
        }
        "MIN" | "CELLMIN" => {
            if vals.is_empty() {
                Err("Ma ERR")
            } else {
                Ok(vals.iter().copied().fold(f64::INFINITY, f64::min))
            }
        }
        "MAX" | "CELLMAX" => {
            if vals.is_empty() {
                Err("Ma ERR")
            } else {
                Ok(vals.iter().copied().fold(f64::NEG_INFINITY, f64::max))
            }
        }
        "COUNT" => Ok(vals.len() as f64),
        "MED" | "MEDIAN" => {
            if vals.is_empty() {
                return Err("Ma ERR");
            }
            let mut sorted = vals.to_vec();
            sorted.sort_by(|a, b| a.total_cmp(b));
            let n = sorted.len();
            Ok(if n % 2 == 1 {
                sorted[n / 2]
            } else {
                0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
            })
        }
        _ => Err("Syn ERR"),
    }
}

fn split_top_level<'a>(s: &'a str, sep: char) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if c == sep && depth == 0 => {
                out.push(&s[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn expand_aggregates(os: &Cg50Os, expr: &str, visited: u32) -> Result<String, &'static str> {
    let bytes = expr.as_bytes();
    let mut out = String::with_capacity(expr.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let prev_is_alpha = i > 0 && (bytes[i - 1].is_ascii_alphabetic() || bytes[i - 1] == b'_');
        if !prev_is_alpha && bytes[i].is_ascii_alphabetic() {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            let ident = &expr[i..j];
            let mut k = j;
            while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                k += 1;
            }
            if k < bytes.len() && bytes[k] == b'(' && is_agg_func(ident) {
                let mut depth = 1usize;
                let mut m = k + 1;
                let mut close_idx = bytes.len();
                let mut closed = false;
                while m < bytes.len() {
                    match bytes[m] {
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                close_idx = m;
                                closed = true;
                                break;
                            }
                        }
                        _ => {}
                    }
                    m += 1;
                }
                let inner = &expr[k + 1..close_idx];
                let mut vals = Vec::new();
                for raw_arg in split_top_level(inner, ',') {
                    let arg = raw_arg.trim();
                    if arg.is_empty() {
                        continue;
                    }
                    let range_parts = split_top_level(arg, ':');
                    if range_parts.len() == 2 {
                        let (c0, r0) = parse_ref(range_parts[0]).ok_or("Ref ERR")?;
                        let (c1, r1) = parse_ref(range_parts[1]).ok_or("Ref ERR")?;
                        for rr in r0.min(r1)..=r0.max(r1) {
                            for cc in c0.min(c1)..=c0.max(c1) {
                                match eval_cell_inner(os, rr, cc, visited) {
                                    CellVal::Num(v) => vals.push(v),
                                    CellVal::Empty | CellVal::Text => {}
                                    CellVal::Err(e) => return Err(e),
                                }
                            }
                        }
                    } else if range_parts.len() > 2 {
                        return Err("Syn ERR");
                    } else if let Some((cc, rr)) = parse_ref(arg) {
                        match eval_cell_inner(os, rr, cc, visited) {
                            CellVal::Num(v) => vals.push(v),
                            CellVal::Empty | CellVal::Text => {}
                            CellVal::Err(e) => return Err(e),
                        }
                    } else {
                        let v = eval_formula_expr(os, arg, visited)?;
                        vals.push(v);
                    }
                }
                let v = eval_aggregate(ident, &vals)?;
                if !v.is_finite() {
                    return Err("Ma ERR");
                }
                out.push_str(&format!("({})", normalize_zero(v)));
                i = if closed { close_idx + 1 } else { bytes.len() };
                continue;
            }
        }
        let ch = expr[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy)]
struct ParsedRef {
    col_abs: bool,
    col: usize,
    row_abs: bool,
    row_one_based: usize,
    end: usize,
}

fn match_ref_at(expr: &str, start: usize) -> Option<ParsedRef> {
    let bytes = expr.as_bytes();
    if start >= bytes.len() {
        return None;
    }
    if start > 0 && (bytes[start - 1].is_ascii_alphabetic() || bytes[start - 1] == b'_') {
        return None;
    }
    let mut i = start;
    let col_abs = if bytes.get(i) == Some(&b'$') {
        i += 1;
        true
    } else {
        false
    };
    let col_b = (*bytes.get(i)?).to_ascii_uppercase();
    if !(b'A'..=b'D').contains(&col_b) {
        return None;
    }
    let col = (col_b - b'A') as usize;
    i += 1;
    let row_abs = if bytes.get(i) == Some(&b'$') {
        i += 1;
        true
    } else {
        false
    };
    let dig_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == dig_start {
        return None;
    }
    if i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'_') {
        return None;
    }
    let row_one_based = expr[dig_start..i].parse::<usize>().ok()?;
    Some(ParsedRef { col_abs, col, row_abs, row_one_based, end: i })
}

fn parse_ref(s: &str) -> Option<(usize, usize)> {
    let trimmed = s.trim();
    let pr = match_ref_at(trimmed, 0)?;
    if pr.end != trimmed.len() {
        return None;
    }
    let r = pr.row_one_based.checked_sub(1)?;
    if pr.col < COLS && r < ROWS {
        Some((pr.col, r))
    } else {
        None
    }
}

fn expand_cell_refs(os: &Cg50Os, expr: &str, visited: u32) -> Result<String, &'static str> {
    let mut out = String::with_capacity(expr.len());
    let mut i = 0usize;
    while i < expr.len() {
        if let Some(pr) = match_ref_at(expr, i) {
            if pr.row_one_based == 0 || pr.row_one_based > ROWS {
                return Err("Ref ERR");
            }
            let r = pr.row_one_based - 1;
            match eval_cell_inner(os, r, pr.col, visited) {
                CellVal::Num(v) => out.push_str(&format!("({})", normalize_zero(v))),
                CellVal::Empty => out.push_str("(0)"),
                CellVal::Text => return Err("Val ERR"),
                CellVal::Err(e) => return Err(e),
            }
            i = pr.end;
            continue;
        }
        let ch = expr[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}

fn shift_formula_down(raw: &str, delta_row: isize) -> String {
    let trimmed = raw.trim();
    if !trimmed.starts_with('=') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len() + 4);
    let mut i = 0usize;
    while i < raw.len() {
        if let Some(pr) = match_ref_at(raw, i) {
            if pr.row_one_based >= 1 && pr.row_one_based <= ROWS {
                if pr.col_abs {
                    out.push('$');
                }
                out.push(col_char(pr.col));
                if pr.row_abs {
                    out.push('$');
                    out.push_str(&pr.row_one_based.to_string());
                } else {
                    let shifted = (pr.row_one_based as isize + delta_row).clamp(1, ROWS as isize) as usize;
                    out.push_str(&shifted.to_string());
                }
                i = pr.end;
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn range_shortcut(r: usize, c: usize, func: &str) -> String {
    if r == 0 {
        format!("={}(A1:A4)", func)
    } else {
        let ch = col_char(c);
        format!("={}({}1:{}{})", func, ch, ch, r)
    }
}

fn insert_edit_func(os: &mut Cg50Os, func: &str) {
    if os.extras.sheet_edit.buf.trim().is_empty() {
        os.extras.sheet_edit.insert_str(&format!("={}(", func));
    } else {
        os.extras.sheet_edit.insert_str(&format!("{}(", func));
    }
}

pub fn handle_sheet_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.sheet_editing {
        match key {
            KeyId::Exit => os.extras.sheet_editing = false,
            KeyId::Left => os.extras.sheet_edit.move_left(),
            KeyId::Right => os.extras.sheet_edit.move_right(),
            KeyId::Up => os.extras.sheet_edit.cursor = 0,
            KeyId::Down => os.extras.sheet_edit.cursor = os.extras.sheet_edit.char_len(),
            KeyId::Del => {
                if shift {
                    os.extras.sheet_edit.delete_at();
                } else {
                    os.extras.sheet_edit.backspace();
                }
            }
            KeyId::AcOn => os.extras.sheet_edit.clear(),
            KeyId::Exe => {
                let r = os.extras.sheet_r;
                let c = os.extras.sheet_c;
                os.extras.sheet_cells[r][c] = os.extras.sheet_edit.buf.trim().to_string();
                os.extras.sheet_editing = false;
                os.extras.sheet_r = (r + 1) % ROWS;
            }
            KeyId::F1 => os.extras.sheet_edit.insert_str("="),
            KeyId::F2 => os.extras.sheet_edit.insert_str(":"),
            KeyId::F3 => insert_edit_func(os, "SUM"),
            KeyId::F4 => insert_edit_func(os, "MEAN"),
            KeyId::F5 => insert_edit_func(os, "MIN"),
            KeyId::F6 => insert_edit_func(os, "MAX"),
            KeyId::Comma if shift && !alpha => os.extras.sheet_edit.insert_str(":"),
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.extras.sheet_edit.insert_str(tok);
                }
            }
        }
        return;
    }

    match key {
        KeyId::Up => os.extras.sheet_r = (os.extras.sheet_r + ROWS - 1) % ROWS,
        KeyId::Down => os.extras.sheet_r = (os.extras.sheet_r + 1) % ROWS,
        KeyId::Left => os.extras.sheet_c = (os.extras.sheet_c + COLS - 1) % COLS,
        KeyId::Right => os.extras.sheet_c = (os.extras.sheet_c + 1) % COLS,
        KeyId::F1 | KeyId::Exe => {
            let cur = os.extras.sheet_cells[os.extras.sheet_r][os.extras.sheet_c].clone();
            os.extras.sheet_edit.set(&cur);
            os.extras.sheet_editing = true;
        }
        KeyId::F2 | KeyId::Del => {
            os.extras.sheet_cells[os.extras.sheet_r][os.extras.sheet_c].clear();
        }
        KeyId::F3 => {
            let (r, c) = (os.extras.sheet_r, os.extras.sheet_c);
            if !os.extras.sheet_cells[r][c].trim().is_empty() {
                if r + 1 < ROWS {
                    let next_val = shift_formula_down(&os.extras.sheet_cells[r][c], 1);
                    os.extras.sheet_cells[r + 1][c] = next_val;
                    os.extras.sheet_r = r + 1;
                }
            } else if r > 0 && !os.extras.sheet_cells[r - 1][c].trim().is_empty() {
                let filled = shift_formula_down(&os.extras.sheet_cells[r - 1][c], 1);
                os.extras.sheet_cells[r][c] = filled;
            }
        }
        KeyId::F4 => {
            let shortcut = range_shortcut(os.extras.sheet_r, os.extras.sheet_c, "SUM");
            os.extras.sheet_edit.set(&shortcut);
            os.extras.sheet_editing = true;
        }
        KeyId::F5 => {
            for row in &mut os.extras.sheet_cells {
                for cell in row {
                    cell.clear();
                }
            }
            os.extras.sheet_r = 0;
            os.extras.sheet_c = 0;
        }
        KeyId::F6 => {
            let shortcut = range_shortcut(os.extras.sheet_r, os.extras.sheet_c, "MEAN");
            os.extras.sheet_edit.set(&shortcut);
            os.extras.sheet_editing = true;
        }
        KeyId::Comma if shift && !alpha => {
            os.extras.sheet_edit.set(":");
            os.extras.sheet_editing = true;
        }
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                os.extras.sheet_edit.set(tok);
                os.extras.sheet_editing = true;
            }
        }
    }
}

fn format_cell_number(v: f64, fmt: DisplayFormat) -> String {
    let s = format_f64(v, fmt);
    if s.chars().count() <= MAX_CELL_CHARS {
        return s;
    }
    if v.is_finite() && v != 0.0 && v.abs() >= 1e-4 && v.abs() < 1e9 {
        for prec in (0..=8).rev() {
            let cand = format!("{:.*}", prec, v);
            let trimmed = if cand.contains('.') {
                cand.trim_end_matches('0').trim_end_matches('.')
            } else {
                cand.as_str()
            };
            let clean = if trimmed == "-0" { "0" } else { trimmed };
            if clean.chars().count() <= MAX_CELL_CHARS {
                return clean.to_string();
            }
        }
    }
    for prec in [4usize, 3, 2] {
        let cand = format!("{:.*e}", prec, v);
        if cand.chars().count() <= MAX_CELL_CHARS {
            return cand;
        }
    }
    truncate_chars(&s, MAX_CELL_CHARS)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    if max_chars <= 1 {
        return "▸".into();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('▸');
    out
}

fn visible_edit_window(buf: &str, cursor: usize, max_chars: usize) -> (String, usize) {
    let chars: Vec<char> = buf.chars().collect();
    let cur = cursor.min(chars.len());
    let win_start = if chars.len() <= max_chars {
        0
    } else if cur + 2 > max_chars {
        (cur + 2 - max_chars).min(chars.len() - max_chars)
    } else {
        0
    };
    let win_end = (win_start + max_chars).min(chars.len());
    let slice: String = chars[win_start..win_end].iter().collect();
    (slice, cur.saturating_sub(win_start))
}

fn draw_cell_content(os: &Cg50Os, c: &mut Canvas, r: usize, col: usize, cell_x: i32, cell_w: i32, ry: i32, sel: bool) {
    let text_y = ry + 6;
    if sel && os.extras.sheet_editing {
        let (vis, _) = visible_edit_window(&os.extras.sheet_edit.buf, os.extras.sheet_edit.cursor, MAX_CELL_CHARS);
        let align_left = os.extras.sheet_edit.buf.starts_with('=') || os.extras.sheet_edit.buf.starts_with('"');
        if align_left {
            c.draw_text(cell_x + 4, text_y, &vis, WHITE, 1);
        } else {
            c.draw_text_right(cell_x + cell_w - 4, text_y, &vis, WHITE, 1);
        }
        return;
    }

    match eval_cell(os, r, col) {
        CellVal::Empty => {}
        CellVal::Num(v) => {
            let txt = format_cell_number(v, os.setup.display_fmt);
            c.draw_text_right(cell_x + cell_w - 4, text_y, &txt, if sel { WHITE } else { BLACK }, 1);
        }
        CellVal::Text => {
            let raw = os.extras.sheet_cells[r][col].trim();
            let stripped = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(raw);
            let txt = truncate_chars(stripped, MAX_CELL_CHARS);
            c.draw_text(cell_x + 4, text_y, &txt, if sel { WHITE } else { BLACK }, 1);
        }
        CellVal::Err(msg) => {
            let txt = truncate_chars(msg, MAX_CELL_CHARS);
            let color = if sel { SHIFT_YELLOW } else { CASIO_RED };
            c.draw_text_right(cell_x + cell_w - 4, text_y, &txt, color, 1);
        }
    }
}

pub fn render_sheet(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);

    let top_row = os.extras.sheet_r.saturating_sub(VISIBLE_ROWS - 1).min(ROWS - VISIBLE_ROWS);

    // Column header strip (y = BODY_Y .. BODY_Y + HDR_H)
    c.fill_vgradient(1, BODY_Y, 382, HDR_H - 1, STATUS_TOP, ROW_ALT);
    // Top-left corner block
    c.fill_vgradient(1, BODY_Y, ROW_HDR_W - 1, HDR_H - 1, STATUS_TOP, STATUS_BOT);
    if top_row > 0 {
        c.draw_text_centered(ROW_HDR_W / 2, BODY_Y + 6, "▲", CASIO_BLUE_DARK, 1);
    }

    for col in 0..COLS {
        let col_x = ROW_HDR_W + (col as i32) * COL_W;
        let cell_x = col_x + 1;
        let cell_w = if col == COLS - 1 { 383 - cell_x } else { COL_W - 1 };
        let col_sel = col == os.extras.sheet_c;
        if col_sel {
            c.fill_rect(cell_x, BODY_Y, cell_w, HDR_H - 1, CASIO_BLUE_LIGHT);
            c.fill_rect(cell_x, BODY_Y + HDR_H - 3, cell_w, 2, CASIO_BLUE);
        }
        let label = format!("{}", col_char(col));
        c.draw_text_centered(
            cell_x + cell_w / 2,
            BODY_Y + 6,
            &label,
            if col_sel { CASIO_BLUE_DARK } else { BLACK },
            1,
        );
    }
    c.fill_rect(0, BODY_Y + HDR_H - 1, 384, 1, SOFTKEY_BORDER);

    // Visible spreadsheet rows (6 rows: 1..6, scrolling smoothly for rows 7..8)
    let mut active_rect: Option<(i32, i32, i32, i32)> = None;
    for vis_r in 0..VISIBLE_ROWS {
        let r = top_row + vis_r;
        let ry = BODY_Y + HDR_H + (vis_r as i32) * ROW_H;
        let row_sel = r == os.extras.sheet_r;

        // Row number header cell
        c.fill_rect(1, ry, ROW_HDR_W - 1, ROW_H - 1, if row_sel { CASIO_BLUE_LIGHT } else { ROW_ALT });
        if row_sel {
            c.fill_rect(ROW_HDR_W - 2, ry, 2, ROW_H - 1, CASIO_BLUE);
        }
        c.draw_text_centered(
            ROW_HDR_W / 2,
            ry + 6,
            &format!("{}", r + 1),
            if row_sel { CASIO_BLUE_DARK } else { INK_MUTED },
            1,
        );

        // Data cells across columns A..D
        for col in 0..COLS {
            let col_x = ROW_HDR_W + (col as i32) * COL_W;
            let cell_x = col_x + 1;
            let cell_w = if col == COLS - 1 { 383 - cell_x } else { COL_W - 1 };
            let sel = r == os.extras.sheet_r && col == os.extras.sheet_c;
            c.fill_rect(cell_x, ry, cell_w, ROW_H - 1, if sel { CASIO_BLUE_DARK } else { WHITE });
            draw_cell_content(os, c, r, col, cell_x, cell_w, ry, sel);
            if sel {
                active_rect = Some((col_x, ry - 1, cell_w + 2, ROW_H + 1));
            }
        }

        // Row horizontal divider
        let border_col = if vis_r == VISIBLE_ROWS - 1 { SOFTKEY_BORDER } else { CARD_BORDER };
        c.fill_rect(0, ry + ROW_H - 1, 384, 1, border_col);
    }

    // Crisp vertical grid borders
    let grid_h = GRID_BOT - BODY_Y;
    c.fill_rect(0, BODY_Y, 1, grid_h, SOFTKEY_BORDER);
    c.fill_rect(ROW_HDR_W, BODY_Y, 1, grid_h, SOFTKEY_BORDER);
    for col in 1..COLS {
        let x = ROW_HDR_W + (col as i32) * COL_W;
        c.fill_rect(x, BODY_Y, 1, HDR_H, SOFTKEY_BORDER);
        c.fill_rect(x, BODY_Y + HDR_H, 1, grid_h - HDR_H - 1, CARD_BORDER);
    }
    c.fill_rect(383, BODY_Y, 1, grid_h, SOFTKEY_BORDER);

    // Crisp outer focus frame around active cell
    if let Some((ax, ay, aw, ah)) = active_rect {
        c.stroke_rect(ax, ay, aw, ah, CASIO_BLUE_DARK);
    }

    // Bottom formula-bar strip (y = 164 .. 192)
    c.fill_rect(0, FORMULA_Y, 384, 1, WHITE);
    c.fill_rect(0, FORMULA_Y + 1, 384, FORMULA_H - 1, ROW_ALT);

    let badge_y = FORMULA_Y + 4;
    let badge_bg = if os.extras.sheet_editing { CASIO_BLUE } else { CASIO_BLUE_DARK };
    c.fill_rect(4, badge_y, 34, 20, badge_bg);
    c.stroke_rect(4, badge_y, 34, 20, BLACK);
    let addr = format!("{}{}", col_char(os.extras.sheet_c), os.extras.sheet_r + 1);
    c.draw_text_centered(21, badge_y + 6, &addr, WHITE, 1);

    let box_x = 41;
    let box_w = 339;
    c.fill_rect(box_x, badge_y, box_w, 20, WHITE);
    c.stroke_rect(box_x, badge_y, box_w, 20, if os.extras.sheet_editing { CASIO_BLUE } else { SOFTKEY_BORDER });

    if os.extras.sheet_editing {
        c.fill_rect(box_x + 1, badge_y + 1, 2, 18, CASIO_BLUE);
        let (vis, cur_rel) = visible_edit_window(&os.extras.sheet_edit.buf, os.extras.sheet_edit.cursor, MAX_BAR_CHARS);
        let text_x = box_x + 7;
        c.draw_text(text_x, badge_y + 6, &vis, BLACK, 1);
        let cur_x = text_x + (cur_rel as i32) * 7;
        if (os.frame_counter / 24) % 2 == 0 {
            let bar_x = if cur_rel > 0 { cur_x - 1 } else { cur_x };
            c.fill_rect(bar_x, badge_y + 3, 2, 13, CASIO_BLUE_DARK);
        } else {
            c.fill_rect(cur_x, badge_y + 15, 6, 2, CASIO_BLUE);
        }
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("="),
                SoftKey::action(":"),
                SoftKey::action("SUM"),
                SoftKey::action("MEAN"),
                SoftKey::action("MIN"),
                SoftKey::action("MAX"),
            ],
        );
    } else {
        let raw = &os.extras.sheet_cells[os.extras.sheet_r][os.extras.sheet_c];
        if !raw.is_empty() {
            let shown = truncate_chars(raw, MAX_BAR_CHARS);
            c.draw_text(box_x + 6, badge_y + 6, &shown, BLACK, 1);
        }
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("EDIT"),
                SoftKey::action("DEL"),
                SoftKey::action("FILL"),
                SoftKey::action("SUM"),
                SoftKey::action("CLR"),
                SoftKey::action("MEAN"),
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sh7305_core::HostWallClock;

    fn new_sheet_os() -> Cg50Os {
        let mut os = Cg50Os::new(HostWallClock::default());
        os.set_key(KeyId::Key4, true);
        os.set_key(KeyId::Key4, false);
        os.step_frame();
        os
    }

    fn tap(os: &mut Cg50Os, key: KeyId) {
        os.set_key(key, true);
        os.set_key(key, false);
        os.step_frame();
    }

    fn assert_num(os: &Cg50Os, r: usize, c: usize, expected: f64) {
        match eval_cell(os, r, c) {
            CellVal::Num(v) => assert!((v - expected).abs() < 1e-9, "cell ({r},{c}): got {v}, expected {expected}"),
            other => panic!("cell ({r},{c}): expected Num({expected}), got {other:?}"),
        }
    }

    #[test]
    fn formulas_aggregates_refs_and_errors() {
        let mut os = new_sheet_os();
        // Default sheet values: A1=10, A2=20, A3=30, A4==SUM(A1:A3), B1==A1*2, B2==A2*2
        assert_num(&os, 0, 0, 10.0);
        assert_num(&os, 3, 0, 60.0);
        assert_num(&os, 0, 1, 20.0);
        assert_num(&os, 1, 1, 40.0);

        // Aggregates ignoring empty cells
        os.extras.sheet_cells[0][2] = "=SUM(A1:A5)".into();
        os.extras.sheet_cells[1][2] = "=MEAN(A1:A5)".into();
        os.extras.sheet_cells[2][2] = "=MIN(A1:A5)".into();
        os.extras.sheet_cells[3][2] = "=MAX(A1:A5)".into();
        assert_num(&os, 0, 2, 120.0);
        assert_num(&os, 1, 2, 30.0);
        assert_num(&os, 2, 2, 10.0);
        assert_num(&os, 3, 2, 60.0);

        // Cell references & composite formulas
        os.extras.sheet_cells[0][3] = "=A1+B1".into();
        os.extras.sheet_cells[1][3] = "=2*A1".into();
        os.extras.sheet_cells[2][3] = "=2×A2+1".into();
        os.extras.sheet_cells[3][3] = "=MAX(A1:A3)-MIN(A1:A3)".into();
        assert_num(&os, 0, 3, 30.0);
        assert_num(&os, 1, 3, 20.0);
        assert_num(&os, 2, 3, 41.0);
        assert_num(&os, 3, 3, 20.0);

        // Circular reference & out-of-range ref & divide by zero
        os.extras.sheet_cells[4][3] = "=D5+1".into();
        assert_eq!(eval_cell(&os, 4, 3), CellVal::Err("Circ ERR"));
        os.extras.sheet_cells[5][3] = "=A9".into();
        assert_eq!(eval_cell(&os, 5, 3), CellVal::Err("Ref ERR"));
        os.extras.sheet_cells[6][3] = "=1/0".into();
        assert_eq!(eval_cell(&os, 6, 3), CellVal::Err("Ma ERR"));
    }

    #[test]
    fn direct_typing_cursor_editing_and_softkeys() {
        let mut os = new_sheet_os();

        // Direct typing on C1 without pressing EDIT first
        tap(&mut os, KeyId::Right);
        tap(&mut os, KeyId::Right);
        assert_eq!((os.extras.sheet_r, os.extras.sheet_c), (0, 2));
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::Key5);
        assert!(os.extras.sheet_editing);
        assert_eq!(os.extras.sheet_edit.buf, "15");
        // Move cursor left and insert '2' -> "125", then Del -> "15", then Right + '0' -> "150"
        tap(&mut os, KeyId::Left);
        tap(&mut os, KeyId::Key2);
        assert_eq!(os.extras.sheet_edit.buf, "125");
        tap(&mut os, KeyId::Del);
        assert_eq!(os.extras.sheet_edit.buf, "15");
        tap(&mut os, KeyId::Right);
        tap(&mut os, KeyId::Key0);
        assert_eq!(os.extras.sheet_edit.buf, "150");
        tap(&mut os, KeyId::Exe);
        assert!(!os.extras.sheet_editing);
        assert_eq!(os.extras.sheet_cells[0][2], "150");
        assert_eq!(os.extras.sheet_r, 1);

        // F1 EDIT + AC clears edit buffer + EXIT cancels without clobbering
        tap(&mut os, KeyId::Up);
        tap(&mut os, KeyId::F1);
        assert!(os.extras.sheet_editing);
        tap(&mut os, KeyId::AcOn);
        assert_eq!(os.extras.sheet_edit.buf, "");
        tap(&mut os, KeyId::Exit);
        assert!(!os.extras.sheet_editing);
        assert_eq!(os.extras.sheet_cells[0][2], "150");

        // F2 DEL clears cell
        tap(&mut os, KeyId::F2);
        assert_eq!(os.extras.sheet_cells[0][2], "");

        // F3 FILL copies B2 (=A2*2) down to B3 (=A3*2 -> 60)
        os.extras.sheet_r = 1;
        os.extras.sheet_c = 1;
        tap(&mut os, KeyId::F3);
        assert_eq!(os.extras.sheet_r, 2);
        assert_eq!(os.extras.sheet_cells[2][1], "=A3*2");
        assert_num(&os, 2, 1, 60.0);

        // Absolute anchor preserved on FILL
        os.extras.sheet_cells[0][2] = "=$A$1+B1".into();
        os.extras.sheet_r = 0;
        os.extras.sheet_c = 2;
        tap(&mut os, KeyId::F3);
        assert_eq!(os.extras.sheet_cells[1][2], "=$A$1+B2");
        assert_num(&os, 1, 2, 50.0);

        // F4 SUM inserts =SUM(A1:A4) shortcut at A5 and EXE evaluates it
        os.extras.sheet_r = 4;
        os.extras.sheet_c = 0;
        tap(&mut os, KeyId::F4);
        assert!(os.extras.sheet_editing);
        assert_eq!(os.extras.sheet_edit.buf, "=SUM(A1:A4)");
        tap(&mut os, KeyId::Exe);
        assert_eq!(os.extras.sheet_cells[4][0], "=SUM(A1:A4)");
        assert_num(&os, 4, 0, 120.0);

        // Edit-mode formula helper softkeys: F1 (=), F2 (:), F3 (SUM), F4 (MEAN), F5 (MIN), F6 (MAX)
        os.extras.sheet_r = 4;
        os.extras.sheet_c = 1;
        tap(&mut os, KeyId::F1); // EDIT empty B5
        tap(&mut os, KeyId::F5); // MIN -> "=MIN("
        assert_eq!(os.extras.sheet_edit.buf, "=MIN(");
        tap(&mut os, KeyId::Alpha);
        tap(&mut os, KeyId::Xot); // A
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::F2); // :
        tap(&mut os, KeyId::Alpha);
        tap(&mut os, KeyId::Xot); // A
        tap(&mut os, KeyId::Key3);
        tap(&mut os, KeyId::RParen);
        tap(&mut os, KeyId::Exe);
        assert_eq!(os.extras.sheet_cells[4][1], "=MIN(A1:A3)");
        assert_num(&os, 4, 1, 10.0);

        // Scrolling down to row 8 renders cleanly
        os.extras.sheet_r = 7;
        os.render();

        // F5 CLR clears entire sheet and resets cursor to A1
        tap(&mut os, KeyId::F5);
        assert_eq!((os.extras.sheet_r, os.extras.sheet_c), (0, 0));
        assert!(os.extras.sheet_cells.iter().flatten().all(|s| s.is_empty()));
    }
}
