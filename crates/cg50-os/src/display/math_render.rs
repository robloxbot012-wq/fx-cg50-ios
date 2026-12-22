use super::canvas::Canvas;
use super::palette::{Rgba, CARD_BORDER, CASIO_BLUE};
use crate::math::{Rational, Value};
use crate::os::frac_edit::{F_BAR, F_CLOSE, F_OPEN, F_WHOLE};

pub struct FracParts {
    pub neg: bool,
    pub whole: Option<String>,
    pub num: String,
    pub den: String,
}

pub fn extract_fraction(val: &Value, mixed: bool, force_decimal: bool) -> Option<FracParts> {
    if force_decimal { return None; }
    let r = match val {
        Value::Exact(r) if r.den > 1 => *r,
        Value::Real(x) => {
            let r = Rational::from_f64_approx(*x, 1000)?;
            if r.den > 1 && r.den <= 500 { r } else { return None; }
        }
        _ => return None,
    };
    let neg = r.num < 0;
    let abs_n = r.num.abs();
    if mixed && abs_n > r.den {
        Some(FracParts {
            neg,
            whole: Some((abs_n / r.den).to_string()),
            num: (abs_n % r.den).to_string(),
            den: r.den.to_string(),
        })
    } else {
        Some(FracParts { neg, whole: None, num: abs_n.to_string(), den: r.den.to_string() })
    }
}

pub fn draw_fraction_right(c: &mut Canvas, right_x: i32, cy: i32, f: &FracParts, color: Rgba) {
    let nw = Canvas::measure_text(&f.num, 1);
    let dw = Canvas::measure_text(&f.den, 1);
    let bar_w = nw.max(dw) + 8;
    let prefix = match (f.neg, &f.whole) {
        (true, Some(w)) => format!("-{w}"),
        (true, None) => "-".into(),
        (false, Some(w)) => w.clone(),
        (false, None) => String::new(),
    };
    let pw = if prefix.is_empty() { 0 } else { Canvas::measure_text(&prefix, 2) + 3 };
    let x0 = right_x - (pw + bar_w);
    if !prefix.is_empty() {
        c.draw_text(x0, cy - 8, &prefix, color, 2);
    }
    let bx = x0 + pw;
    c.draw_text_centered(bx + bar_w / 2, cy - 11, &f.num, color, 1);
    c.fill_rect(bx, cy - 1, bar_w, 2, color);
    c.draw_text_centered(bx + bar_w / 2, cy + 3, &f.den, color, 1);
}

pub fn has_math_frac(expr: &str) -> bool {
    expr.contains(F_OPEN)
}

fn draw_text_rad(c: &mut Canvas, mut x: i32, y: i32, text: &str, color: Rgba, scale: i32) {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let s: String = chars[i..=i].iter().collect();
        c.draw_text(x, y, &s, color, scale);
        if chars[i] == '√' {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') { j += 1; }
            if j > i + 1 {
                let rad_w = ((j - i - 1) as i32) * 7 * scale;
                c.fill_rect(x + 5 * scale, y, rad_w + scale, scale.min(2), color);
            }
        }
        x += 7 * scale;
        i += 1;
    }
}

fn draw_slot(c: &mut Canvas, x: i32, y: i32, text: &str, active: bool, color: Rgba) {
    if text.is_empty() {
        c.stroke_rect(x, y - 1, 8, 10, if active { CASIO_BLUE } else { CARD_BORDER });
    } else {
        draw_text_rad(c, x, y, text, color, 1);
    }
}

pub fn draw_math_right(c: &mut Canvas, right_x: i32, cy: i32, expr: &str, main_scale: i32, color: Rgba) {
    let chars: Vec<char> = expr.chars().collect();
    let mut scale = main_scale;
    let mut w = measure_math_line(&chars, scale);
    if w > 350 && scale > 1 {
        scale = 1;
        w = measure_math_line(&chars, scale);
    }
    let x0 = (right_x - w).max(8);
    draw_math_line(c, x0, cy, (right_x - x0).max(40), expr, None, scale, color, CASIO_BLUE);
}

pub fn draw_math_line(
    c: &mut Canvas,
    x0: i32,
    cy: i32,
    max_w: i32,
    expr: &str,
    cursor: Option<usize>,
    main_scale: i32,
    color: Rgba,
    cursor_color: Rgba,
) {
    let chars: Vec<char> = expr.chars().collect();
    let total_w = measure_math_line(&chars, main_scale);
    let shift = if total_w > max_w { total_w - max_w } else { 0 };
    let mut x = x0 - shift;
    let mut i = 0usize;
    let mut cur_rect: Option<(i32, i32, i32)> = None;

    while i < chars.len() {
        if cursor == Some(i) {
            cur_rect = Some((x, cy - 4 * main_scale - 1, 8 * main_scale + 2));
        }
        if chars[i] == F_OPEN {
            if let Some((w_opt, bar, close)) = find_frac(&chars, i) {
                let (w_str, num_start) = match w_opt {
                    Some(wi) => (Some(chars[i + 1..wi].iter().collect::<String>()), wi + 1),
                    None => (None, i + 1),
                };
                let n_str: String = chars[num_start..bar].iter().collect();
                let d_str: String = chars[bar + 1..close].iter().collect();
                if let Some(ws) = &w_str {
                    let ww = (ws.chars().count() as i32 * 7).max(9);
                    let act = cursor.is_some_and(|k| k >= i + 1 && k <= w_opt.unwrap());
                    if x >= x0 - 20 { draw_slot(c, x, cy - 4, ws, act, color); }
                    if act { cur_rect = Some((x + (cursor.unwrap() - (i + 1)) as i32 * 7, cy - 5, 10)); }
                    x += ww + 3;
                }
                let nw = (n_str.chars().count() as i32 * 7).max(9);
                let dw = (d_str.chars().count() as i32 * 7).max(9);
                let bw = nw.max(dw) + 6;
                let nx = x + (bw - nw) / 2;
                let dx = x + (bw - dw) / 2;
                let act_n = cursor.is_some_and(|k| k >= num_start && k <= bar);
                let act_d = cursor.is_some_and(|k| k >= bar + 1 && k <= close);
                if x + bw >= x0 {
                    draw_slot(c, nx, cy - 11, &n_str, act_n, color);
                    c.fill_rect(x, cy - 1, bw, if main_scale >= 2 { 2 } else { 1 }, color);
                    draw_slot(c, dx, cy + 3, &d_str, act_d, color);
                }
                if act_n { cur_rect = Some((nx + (cursor.unwrap() - num_start) as i32 * 7, cy - 11, 10)); }
                if act_d { cur_rect = Some((dx + (cursor.unwrap() - (bar + 1)) as i32 * 7, cy + 1, 10)); }
                x += bw + 2;
                i = close + 1;
                continue;
            }
        }
        let s: String = chars[i..=i].iter().collect();
        if x >= x0 - 14 {
            c.draw_text(x, cy - 4 * main_scale, &s, color, main_scale);
            if chars[i] == '√' {
                let mut j = i + 1;
                while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') { j += 1; }
                if j > i + 1 {
                    let rad_w = ((j - i - 1) as i32) * 7 * main_scale;
                    c.fill_rect(x + 5 * main_scale, cy - 4 * main_scale, rad_w + main_scale, main_scale.min(2), color);
                }
            }
        }
        x += 7 * main_scale;
        i += 1;
    }
    if cursor == Some(chars.len()) {
        cur_rect = Some((x, cy - 4 * main_scale - 1, 8 * main_scale + 2));
    }
    if let Some((cx, ry, rh)) = cur_rect {
        if cx >= x0 && cx <= x0 + max_w + 4 {
            c.fill_rect(cx, ry, 2, rh, cursor_color);
        }
    }
}

fn find_frac(chars: &[char], o: usize) -> Option<(Option<usize>, usize, usize)> {
    let (mut w, mut bar) = (None, None);
    for j in (o + 1)..chars.len() {
        if chars[j] == F_WHOLE && w.is_none() { w = Some(j); }
        else if chars[j] == F_BAR && bar.is_none() { bar = Some(j); }
        else if chars[j] == F_CLOSE { return Some((w, bar?, j)); }
    }
    None
}

fn measure_math_line(chars: &[char], main_scale: i32) -> i32 {
    let (mut x, mut i) = (0i32, 0usize);
    while i < chars.len() {
        if chars[i] == F_OPEN {
            if let Some((w_opt, bar, close)) = find_frac(chars, i) {
                if let Some(wi) = w_opt { x += ((wi - (i + 1)) as i32 * 7).max(9) + 3; }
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
