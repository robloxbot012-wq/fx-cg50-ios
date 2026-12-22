use crate::display::*;
use crate::math::{eval_with_x, exact_real_math, format_f64, DisplayFormat, ExactRoot};
use crate::os::app_states::EqView;
use crate::os::frac_edit::{F_BAR, F_CLOSE, F_OPEN, F_WHOLE};
use crate::os::Cg50Os;

use super::equation::{parse_coeff, visible_poly_roots};

pub fn render_equation(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    match os.eq.view {
        EqView::Menu => render_menu(os, c),
        EqView::SimlEdit => render_siml_edit(os, c),
        EqView::SimlSol => render_siml_sol(os, c),
        EqView::PolyEdit => render_poly_edit(os, c),
        EqView::PolySol => render_poly_sol(os, c),
        EqView::Solver => render_solver(os, c),
    }
}

fn render_menu(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, 21, ROW_ALT);
    c.fill_rect(0, BODY_Y + 21, 384, 1, CARD_BORDER);
    c.draw_text(12, BODY_Y + 7, "Select Equation Type", CASIO_BLUE_DARK, 1);
    c.draw_text_right(372, BODY_Y + 7, "F1-F3", INK_MUTED, 1);

    let items = [
        ("F1", "Simultaneous", "anX+bnY=cn", "2×2 / 3×3 Linear System"),
        ("F2", "Polynomial", "aX²+bX+c=0", "Degree 2, 3, or 4 (Exact)"),
        ("F3", "Solver", "f(X)=0", "Numeric Root Finder"),
    ];
    let sel_idx = os.eq.row % 3;
    for (i, (fk, name, formula, desc)) in items.iter().enumerate() {
        let y = BODY_Y + 30 + (i as i32) * 42;
        let sel = i == sel_idx;
        c.fill_rect(12, y, 360, 36, if sel { CASIO_BLUE_LIGHT } else { WHITE });
        c.stroke_rect(12, y, 360, 36, if sel { CASIO_BLUE } else { CARD_BORDER });
        if sel {
            c.fill_rect(12, y, 3, 36, CASIO_BLUE_DARK);
        }
        c.fill_rect(20, y + 8, 28, 20, CASIO_BLUE_DARK);
        c.draw_text_centered(34, y + 14, fk, WHITE, 1);
        c.draw_text(56, y + 7, name, if sel { CASIO_BLUE_DARK } else { BLACK }, 1);
        c.draw_text(56, y + 21, desc, INK_MUTED, 1);
        c.draw_text_right(362, y + 7, formula, CASIO_BLUE, 1);
    }
    draw_softkey_bar(
        c,
        &[
            SoftKey::action("SIML"),
            SoftKey::action("POLY"),
            SoftKey::action("SOLV"),
            None,
            None,
            None,
        ],
    );
}

fn poly_formula(deg: usize) -> &'static str {
    match deg {
        2 => "aX²+bX+c=0",
        3 => "aX³+bX²+cX+d=0",
        _ => "aX⁴+bX³+cX²+dX+e=0",
    }
}

fn format_poly_summary(coeffs: &[f64], fmt: DisplayFormat) -> String {
    let deg = coeffs.len().saturating_sub(1);
    let mut out = String::new();
    for (i, &c) in coeffs.iter().enumerate() {
        if !c.is_finite() || c.abs() < 1e-12 {
            continue;
        }
        let pow = deg - i;
        let neg = c < 0.0;
        let mag = c.abs();
        if out.is_empty() {
            if neg {
                out.push('-');
            }
        } else {
            out.push(if neg { '-' } else { '+' });
        }
        if pow == 0 || (mag - 1.0).abs() >= 1e-12 {
            out.push_str(&format_f64(mag, fmt));
        }
        match pow {
            0 => {}
            1 => out.push('X'),
            2 => out.push_str("X²"),
            3 => out.push_str("X³"),
            4 => out.push_str("X⁴"),
            p => out.push_str(&format!("X^{p}")),
        }
    }
    if out.is_empty() {
        "0=0".into()
    } else {
        out.push_str("=0");
        out
    }
}

fn format_siml_summary(a: &[Vec<f64>], b: &[f64], n: usize, fmt: DisplayFormat) -> String {
    let vars = ["X", "Y", "Z"];
    let mut eqs = Vec::with_capacity(n);
    for r in 0..n.min(a.len()).min(b.len()) {
        let mut lhs = String::new();
        for (col, &c) in a[r].iter().take(n).enumerate() {
            if !c.is_finite() || c.abs() < 1e-12 {
                continue;
            }
            let neg = c < 0.0;
            let mag = c.abs();
            if lhs.is_empty() {
                if neg {
                    lhs.push('-');
                }
            } else {
                lhs.push(if neg { '-' } else { '+' });
            }
            if (mag - 1.0).abs() >= 1e-12 {
                lhs.push_str(&format_f64(mag, fmt));
            }
            lhs.push_str(vars[col.min(2)]);
        }
        if lhs.is_empty() {
            lhs.push('0');
        }
        eqs.push(format!("{lhs}={}", format_f64(b[r], fmt)));
    }
    eqs.join(" , ")
}

fn linearize_frac_for_cell(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            F_OPEN | F_CLOSE => {}
            F_WHOLE | F_BAR => out.push('⌟'),
            _ => out.push(ch),
        }
    }
    out
}

fn fit_cell_text(s: &str, max_px: i32, keep_tail: bool) -> String {
    let max_chars = (max_px / 7).max(1) as usize;
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        return s.to_string();
    }
    if max_chars <= 1 {
        return "▸".into();
    }
    if keep_tail {
        let start = chars.len() - (max_chars - 1);
        let mut out = String::from("◀");
        for ch in &chars[start..] {
            out.push(*ch);
        }
        out
    } else {
        let mut out: String = chars[..max_chars - 1].iter().collect();
        out.push('▸');
        out
    }
}

fn estimate_math_width(expr: &str, main_scale: i32) -> i32 {
    let chars: Vec<char> = expr.chars().collect();
    let (mut x, mut i) = (0i32, 0usize);
    while i < chars.len() {
        if chars[i] == F_OPEN {
            let (mut w_idx, mut bar, mut close) = (None, None, None);
            for j in (i + 1)..chars.len() {
                if chars[j] == F_WHOLE && w_idx.is_none() {
                    w_idx = Some(j);
                } else if chars[j] == F_BAR && bar.is_none() {
                    bar = Some(j);
                } else if chars[j] == F_CLOSE {
                    close = Some(j);
                    break;
                }
            }
            if let (Some(b), Some(cl)) = (bar, close) {
                if let Some(wi) = w_idx {
                    x += ((wi - (i + 1)) as i32 * 7).max(9) + 3;
                }
                let ns = w_idx.map(|wi| wi + 1).unwrap_or(i + 1);
                let nw = ((b - ns) as i32 * 7).max(9);
                let dw = ((cl - (b + 1)) as i32 * 7).max(9);
                x += nw.max(dw) + 8;
                i = cl + 1;
                continue;
            }
        }
        x += 7 * main_scale;
        i += 1;
    }
    x
}

fn draw_header_badge(c: &mut Canvas, right_x: i32, y: i32, text: &str, active: bool) {
    let tw = Canvas::measure_text(text, 1);
    let bw = tw + 10;
    let bx = right_x - bw;
    let bg = if active { CASIO_BLUE_DARK } else { WHITE };
    let fg = if active { WHITE } else { CASIO_BLUE_DARK };
    c.fill_rect(bx, y, bw, 13, bg);
    c.stroke_rect(bx, y, bw, 13, if active { CASIO_BLUE_DARK } else { CARD_BORDER });
    c.draw_text_centered(bx + bw / 2, y + 3, text, fg, 1);
}

fn render_poly_edit(os: &Cg50Os, c: &mut Canvas) {
    let n = os.eq.poly_c.len();
    let names = ["a", "b", "c", "d", "e"];

    // Top formula header bar (y = 24..40)
    c.fill_rect(0, BODY_Y, 384, 17, ROW_ALT);
    c.fill_rect(0, BODY_Y + 17, 384, 1, GRID_LIGHT);
    c.draw_text(10, BODY_Y + 5, poly_formula(os.eq.poly_deg), BLACK, 1);
    draw_header_badge(c, 374, BODY_Y + 2, &format!("Deg {}", os.eq.poly_deg), true);

    // Live entered polynomial summary strip (y = 42..56)
    let mut live_c = os.eq.poly_c.clone();
    if os.eq.editing {
        if let Some(v) = parse_coeff(&os.eq.edit.buf, os) {
            if os.eq.col < live_c.len() {
                live_c[os.eq.col] = v;
            }
        }
    }
    let summary = fit_cell_text(&format_poly_summary(&live_c, os.setup.display_fmt), 360, false);
    c.fill_rect(0, BODY_Y + 18, 384, 15, CASIO_BLUE_LIGHT);
    c.fill_rect(0, BODY_Y + 33, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 22, &summary, CASIO_BLUE_DARK, 1);

    // Crisp bordered coefficient spreadsheet (zero missing 1px edges)
    let (x0, ty, hh, rh) = (12, BODY_Y + 46, 20, 26);
    let cw = 360 / (n as i32);
    let tw = cw * (n as i32);
    let th = hh + rh + 1;

    // 1. Paint all cell interiors first
    for (col, _) in os.eq.poly_c.iter().enumerate() {
        let x = x0 + (col as i32) * cw;
        let sel = col == os.eq.col;
        c.fill_rect(x + 1, ty + 1, cw - 1, hh - 1, if sel { CASIO_BLUE_LIGHT } else { ROW_ALT });
        c.fill_rect(x + 1, ty + hh + 1, cw - 1, rh - 1, if sel { CASIO_BLUE_DARK } else { WHITE });
    }
    // 2. Paint internal dividers strictly within outer border
    c.fill_rect(x0 + 1, ty + hh, tw - 1, 1, SOFTKEY_BORDER);
    for col in 1..n {
        let x = x0 + (col as i32) * cw;
        c.fill_rect(x, ty + 1, 1, th - 2, SOFTKEY_BORDER);
    }
    // 3. Paint outer border LAST so every 1px edge is guaranteed intact
    c.stroke_rect(x0, ty, tw + 1, th, SOFTKEY_BORDER);

    // 4. Paint cell labels and clamped values
    for (col, &v) in os.eq.poly_c.iter().enumerate() {
        let x = x0 + (col as i32) * cw;
        let sel = col == os.eq.col;
        c.draw_text_centered(
            x + cw / 2,
            ty + 6,
            names[col.min(4)],
            if sel { CASIO_BLUE_DARK } else { BLACK },
            1,
        );
        let raw_txt = if sel && os.eq.editing {
            linearize_frac_for_cell(&os.eq.edit.buf)
        } else {
            format_f64(v, os.setup.display_fmt)
        };
        let txt = fit_cell_text(&raw_txt, cw - 8, sel && os.eq.editing);
        c.draw_text_right(x + cw - 4, ty + hh + 9, &txt, if sel { WHITE } else { BLACK }, 1);
    }

    // Bottom Casio input/value box
    let lbl = format!("{}=", names[os.eq.col.min(4)]);
    if os.eq.editing {
        draw_bottom_editor(c, &lbl, &os.eq.edit.buf, os.eq.edit.cursor, os.setup.math_io);
    } else {
        let cur_val = os.eq.poly_c[os.eq.col.min(n - 1)];
        let dec = format_f64(cur_val, os.setup.display_fmt);
        draw_bottom_preview(c, &lbl, None, &dec, None);
    }

    draw_softkey_bar(
        c,
        &[
            SoftKey::selected("SOLV"),
            SoftKey::action("CLR"),
            SoftKey::action("Deg2"),
            SoftKey::action("Deg3"),
            SoftKey::action("Deg4"),
            SoftKey::action("EXIT"),
        ],
    );
}

fn render_poly_sol(os: &Cg50Os, c: &mut Canvas) {
    // Top formula header bar (y = 24..40)
    c.fill_rect(0, BODY_Y, 384, 16, ROW_ALT);
    c.fill_rect(0, BODY_Y + 16, 384, 1, GRID_LIGHT);
    c.draw_text(10, BODY_Y + 4, poly_formula(os.eq.poly_deg), BLACK, 1);
    draw_header_badge(
        c,
        374,
        BODY_Y + 2,
        if os.setup.complex { "a+bi" } else { "Real" },
        os.setup.complex,
    );

    // Entered polynomial summary sub-bar (y = 41..55)
    c.fill_rect(0, BODY_Y + 17, 384, 14, CASIO_BLUE_LIGHT);
    c.fill_rect(0, BODY_Y + 31, 384, 1, CARD_BORDER);
    let summary_full = format_poly_summary(&os.eq.poly_c, os.setup.display_fmt);
    let hidden_cplx = !os.setup.complex
        && os
            .eq
            .poly_exact
            .as_ref()
            .map(|all| all.iter().any(|r| r.im.abs() > 1e-10))
            .unwrap_or(false);
    let right_note = if hidden_cplx { "F2:a+bi" } else { "" };
    let max_sum_px = if right_note.is_empty() { 364 } else { 300 };
    c.draw_text(
        10,
        BODY_Y + 20,
        &fit_cell_text(&summary_full, max_sum_px, false),
        CASIO_BLUE_DARK,
        1,
    );
    if !right_note.is_empty() {
        c.draw_text_right(374, BODY_Y + 20, right_note, INK_MUTED, 1);
    }

    match visible_poly_roots(os) {
        Ok(roots) if roots.is_empty() => {
            draw_status_card(
                c,
                "No Real Roots",
                "Press F2 [CPLX] for a+bi roots",
                CASIO_BLUE_DARK,
            );
        }
        Ok(roots) => {
            let sel = os.eq.sol_sel.min(roots.len().saturating_sub(1));
            draw_sol_table(c, &roots, sel);
            if let Some(r) = roots.get(sel) {
                let lbl = if roots.len() == 1 {
                    "X".into()
                } else {
                    format!("X{}", ["₁", "₂", "₃", "₄"][sel.min(3)])
                };
                let show_math = os.setup.math_io && !os.eq.sol_decimal;
                let tag = sol_mode_tag(os, r.math_str != r.dec_str);
                draw_bottom_preview(
                    c,
                    &lbl,
                    tag,
                    &r.dec_str,
                    if show_math { Some(&r.math_str) } else { None },
                );
            }
        }
        Err(e) => {
            draw_status_card(c, e, "Press F1 [REPT] to edit coefficients", CASIO_RED);
        }
    }

    let cplx_sk = if os.setup.complex {
        SoftKey::selected("CPLX")
    } else {
        SoftKey::action("CPLX")
    };
    draw_softkey_bar(
        c,
        &[
            SoftKey::action("REPT"),
            cplx_sk,
            None,
            None,
            None,
            SoftKey::action("EXIT"),
        ],
    );
}

fn draw_sol_table(c: &mut Canvas, roots: &[&ExactRoot], sel: usize) {
    let (x0, y0, tw, lw, rh) = (10, BODY_Y + 35, 364, 46, 22);
    let rows = roots.len().min(4);
    let th = rh * (rows as i32) + 1;

    // 1. Cell interiors
    for i in 0..rows {
        let y = y0 + (i as i32) * rh;
        let active = i == sel;
        c.fill_rect(x0 + 1, y + 1, lw - 1, rh - 1, if active { CASIO_BLUE_LIGHT } else { ROW_ALT });
        c.fill_rect(
            x0 + lw + 1,
            y + 1,
            tw - lw - 2,
            rh - 1,
            if active { CASIO_BLUE_DARK } else { WHITE },
        );
    }
    // 2. Internal row dividers (strictly inside outer border)
    for i in 1..rows {
        let y = y0 + (i as i32) * rh;
        c.fill_rect(x0 + 1, y, tw - 2, 1, GRID_LIGHT);
    }
    // 3. Vertical label divider (strictly inside outer border)
    c.fill_rect(x0 + lw, y0 + 1, 1, th - 2, SOFTKEY_BORDER);
    // 4. Outer border LAST -> zero missing 1px edges!
    c.stroke_rect(x0, y0, tw, th, SOFTKEY_BORDER);

    // 5. Text
    for (i, r) in roots.iter().take(4).enumerate() {
        let y = y0 + (i as i32) * rh;
        let active = i == sel;
        let lbl = if roots.len() == 1 {
            "X".into()
        } else {
            format!("X{}", ["₁", "₂", "₃", "₄"][i.min(3)])
        };
        c.draw_text_centered(x0 + lw / 2, y + 7, &lbl, CASIO_BLUE_DARK, 1);
        let txt = fit_cell_text(&r.dec_str, tw - lw - 14, false);
        c.draw_text_right(x0 + tw - 8, y + 7, &txt, if active { WHITE } else { BLACK }, 1);
    }
}

fn render_siml_edit(os: &Cg50Os, c: &mut Canvas) {
    let n = os.eq.siml_n;
    // Header bar (y = 24..43)
    c.fill_rect(0, BODY_Y, 384, 19, ROW_ALT);
    c.fill_rect(0, BODY_Y + 19, 384, 1, CARD_BORDER);
    c.draw_text(
        10,
        BODY_Y + 6,
        if n == 2 { "anX+bnY=cn" } else { "anX+bnY+cnZ=dn" },
        BLACK,
        1,
    );
    draw_header_badge(c, 374, BODY_Y + 3, if n == 2 { "2×2" } else { "3×3" }, true);

    // Bordered spreadsheet with integrated row-number header column (zero missing 1px edges)
    let cols = if n == 2 { ["a", "b", "c", ""] } else { ["a", "b", "c", "d"] };
    let (x0, rw, hh) = (10, 24, 19);
    let (y0, rh) = if n == 2 { (BODY_Y + 32, 27) } else { (BODY_Y + 26, 25) };
    let cw = (364 - rw) / ((n + 1) as i32);
    let tw = rw + cw * ((n + 1) as i32);
    let th = hh + (n as i32) * rh + 1;

    // 1. Paint all cell interiors
    c.fill_rect(x0 + 1, y0 + 1, rw - 1, hh - 1, ROW_ALT);
    for col in 0..=n {
        let x = x0 + rw + (col as i32) * cw;
        let active_col = col == os.eq.col;
        c.fill_rect(
            x + 1,
            y0 + 1,
            cw - 1,
            hh - 1,
            if active_col { CASIO_BLUE_LIGHT } else { ROW_ALT },
        );
    }
    for r in 0..n {
        let y = y0 + hh + (r as i32) * rh;
        let active_row = r == os.eq.row;
        c.fill_rect(
            x0 + 1,
            y + 1,
            rw - 1,
            rh - 1,
            if active_row { CASIO_BLUE_LIGHT } else { ROW_ALT },
        );
        for col in 0..=n {
            let x = x0 + rw + (col as i32) * cw;
            let sel = r == os.eq.row && col == os.eq.col;
            c.fill_rect(x + 1, y + 1, cw - 1, rh - 1, if sel { CASIO_BLUE_DARK } else { WHITE });
        }
    }

    // 2. Internal dividers
    c.fill_rect(x0 + 1, y0 + hh, tw - 1, 1, SOFTKEY_BORDER);
    for r in 1..n {
        let y = y0 + hh + (r as i32) * rh;
        c.fill_rect(x0 + 1, y, rw - 1, 1, SOFTKEY_BORDER);
        c.fill_rect(x0 + rw + 1, y, tw - rw - 1, 1, GRID_LIGHT);
    }
    c.fill_rect(x0 + rw, y0 + 1, 1, th - 2, SOFTKEY_BORDER);
    for col in 1..=n {
        let x = x0 + rw + (col as i32) * cw;
        c.fill_rect(x, y0 + 1, 1, hh - 1, SOFTKEY_BORDER);
        c.fill_rect(x, y0 + hh + 1, 1, th - hh - 2, GRID_LIGHT);
    }

    // 3. Outer border LAST
    c.stroke_rect(x0, y0, tw + 1, th, SOFTKEY_BORDER);

    // 4. Headers & values
    for col in 0..=n {
        let x = x0 + rw + (col as i32) * cw;
        let active_col = col == os.eq.col;
        c.draw_text_centered(
            x + cw / 2,
            y0 + 6,
            cols[col],
            if active_col { CASIO_BLUE_DARK } else { BLACK },
            1,
        );
    }
    for r in 0..n {
        let y = y0 + hh + (r as i32) * rh;
        c.draw_text_centered(
            x0 + rw / 2,
            y + (rh - 7) / 2,
            &format!("{}", r + 1),
            if r == os.eq.row { CASIO_BLUE_DARK } else { INK_MUTED },
            1,
        );
        for col in 0..=n {
            let x = x0 + rw + (col as i32) * cw;
            let sel = r == os.eq.row && col == os.eq.col;
            let v = if col < n { os.eq.siml_a[r][col] } else { os.eq.siml_b[r] };
            let raw_txt = if sel && os.eq.editing {
                linearize_frac_for_cell(&os.eq.edit.buf)
            } else {
                format_f64(v, os.setup.display_fmt)
            };
            let txt = fit_cell_text(&raw_txt, cw - 8, sel && os.eq.editing);
            c.draw_text_right(
                x + cw - 4,
                y + (rh - 7) / 2,
                &txt,
                if sel { WHITE } else { BLACK },
                1,
            );
        }
    }

    let sub = ["₁", "₂", "₃"][os.eq.row.min(2)];
    let lbl = format!("{}{}=", cols[os.eq.col.min(3)], sub);
    if os.eq.editing {
        draw_bottom_editor(c, &lbl, &os.eq.edit.buf, os.eq.edit.cursor, os.setup.math_io);
    } else {
        let cur = if os.eq.col < n {
            os.eq.siml_a[os.eq.row][os.eq.col]
        } else {
            os.eq.siml_b[os.eq.row]
        };
        let dec = format_f64(cur, os.setup.display_fmt);
        draw_bottom_preview(c, &lbl, None, &dec, None);
    }

    draw_softkey_bar(
        c,
        &[
            SoftKey::selected("SOLV"),
            SoftKey::action("CLR"),
            SoftKey::action("2×2"),
            SoftKey::action("3×3"),
            None,
            SoftKey::action("EXIT"),
        ],
    );
}

fn render_siml_sol(os: &Cg50Os, c: &mut Canvas) {
    let n = os.eq.siml_n;
    // Header bar (y = 24..40)
    c.fill_rect(0, BODY_Y, 384, 16, ROW_ALT);
    c.fill_rect(0, BODY_Y + 16, 384, 1, GRID_LIGHT);
    c.draw_text(
        10,
        BODY_Y + 4,
        if n == 2 { "anX+bnY=cn" } else { "anX+bnY+cnZ=dn" },
        BLACK,
        1,
    );
    draw_header_badge(c, 374, BODY_Y + 2, if n == 2 { "2×2" } else { "3×3" }, true);

    // Entered linear system summary sub-bar (y = 41..55)
    c.fill_rect(0, BODY_Y + 17, 384, 14, CASIO_BLUE_LIGHT);
    c.fill_rect(0, BODY_Y + 31, 384, 1, CARD_BORDER);
    let sys_sum = fit_cell_text(
        &format_siml_summary(&os.eq.siml_a, &os.eq.siml_b, n, os.setup.display_fmt),
        364,
        false,
    );
    c.draw_text(10, BODY_Y + 20, &sys_sum, CASIO_BLUE_DARK, 1);

    match &os.eq.siml_sol {
        Ok(sol) => {
            let mixed = os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac);
            let sel = os.eq.sol_sel.min(sol.len().saturating_sub(1));
            let (x0, y0, tw, lw, rh) = (10, BODY_Y + 37, 364, 46, 24);
            let rows = sol.len().min(3);
            let th = rh * (rows as i32) + 1;

            // 1. Cell interiors
            for i in 0..rows {
                let y = y0 + (i as i32) * rh;
                let active = i == sel;
                c.fill_rect(
                    x0 + 1,
                    y + 1,
                    lw - 1,
                    rh - 1,
                    if active { CASIO_BLUE_LIGHT } else { ROW_ALT },
                );
                c.fill_rect(
                    x0 + lw + 1,
                    y + 1,
                    tw - lw - 2,
                    rh - 1,
                    if active { CASIO_BLUE_DARK } else { WHITE },
                );
            }
            // 2. Internal row dividers
            for i in 1..rows {
                let y = y0 + (i as i32) * rh;
                c.fill_rect(x0 + 1, y, tw - 2, 1, GRID_LIGHT);
            }
            // 3. Vertical label divider
            c.fill_rect(x0 + lw, y0 + 1, 1, th - 2, SOFTKEY_BORDER);
            // 4. Outer border LAST
            c.stroke_rect(x0, y0, tw, th, SOFTKEY_BORDER);

            // 5. Text
            let vars = ["X", "Y", "Z"];
            for (i, &v) in sol.iter().take(3).enumerate() {
                let y = y0 + (i as i32) * rh;
                let active = i == sel;
                c.draw_text_centered(x0 + lw / 2, y + 8, vars[i.min(2)], CASIO_BLUE_DARK, 1);
                let dec = fit_cell_text(&format_f64(v, os.setup.display_fmt), tw - lw - 14, false);
                c.draw_text_right(x0 + tw - 8, y + 8, &dec, if active { WHITE } else { BLACK }, 1);
            }
            if let Some(&v) = sol.get(sel) {
                let dec = format_f64(v, os.setup.display_fmt);
                let exact_opt = if os.setup.math_io { exact_real_math(v, mixed) } else { None };
                let has_exact = exact_opt.as_deref().is_some_and(|m| m != dec);
                let math_opt = if !os.eq.sol_decimal { exact_opt } else { None };
                let tag = sol_mode_tag(os, has_exact);
                draw_bottom_preview(c, vars[sel.min(2)], tag, &dec, math_opt.as_deref());
            }
        }
        Err(e) => {
            draw_status_card(c, e, "Press F1 [REPT] to edit coefficients", CASIO_RED);
        }
    }
    draw_softkey_bar(
        c,
        &[SoftKey::action("REPT"), None, None, None, None, SoftKey::action("EXIT")],
    );
}

fn render_solver(os: &Cg50Os, c: &mut Canvas) {
    let on_x_row = os.eq.row == 1;
    // Header bar (y = 24..41)
    c.fill_rect(0, BODY_Y, 384, 17, ROW_ALT);
    c.fill_rect(0, BODY_Y + 17, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 5, "Solver", BLACK, 1);
    draw_header_badge(c, 374, BODY_Y + 2, "f(X)=0", true);

    // Row 0: Eq: Natural Display input box (y = 46..78)
    let eq_y = BODY_Y + 22;
    let eq_h = 32;
    c.fill_rect(10, eq_y, 32, eq_h, if !on_x_row { CASIO_BLUE_DARK } else { ROW_ALT });
    c.fill_rect(42, eq_y, 332, eq_h, WHITE);
    c.fill_rect(42, eq_y + 1, 1, eq_h - 2, if !on_x_row { CASIO_BLUE } else { SOFTKEY_BORDER });
    c.stroke_rect(10, eq_y, 364, eq_h, if !on_x_row { CASIO_BLUE } else { SOFTKEY_BORDER });
    c.draw_text_centered(26, eq_y + 12, "Eq:", if !on_x_row { WHITE } else { CASIO_BLUE_DARK }, 1);
    let eq_cur = if !on_x_row { Some(os.eq.solver_expr.cursor) } else { None };
    draw_math_line(c, 48, eq_y + 16, 320, &os.eq.solver_expr.buf, eq_cur, 1, BLACK, CASIO_BLUE);

    // Row 1: X= row (y = 84..109)
    let xy = BODY_Y + 60;
    let xh = 24;
    c.fill_rect(11, xy + 1, 45, xh - 1, if on_x_row { CASIO_BLUE_LIGHT } else { ROW_ALT });
    c.fill_rect(57, xy + 1, 316, xh - 1, if on_x_row { CASIO_BLUE_DARK } else { WHITE });
    c.fill_rect(56, xy + 1, 1, xh - 1, SOFTKEY_BORDER);
    c.stroke_rect(10, xy, 364, xh + 1, if on_x_row { CASIO_BLUE } else { SOFTKEY_BORDER });
    c.draw_text_centered(33, xy + 8, "X=", CASIO_BLUE_DARK, 1);
    let x_raw = if on_x_row && os.eq.editing {
        linearize_frac_for_cell(&os.eq.edit.buf)
    } else {
        format_f64(os.eq.solver_x, os.setup.display_fmt)
    };
    let x_txt = fit_cell_text(&x_raw, 304, on_x_row && os.eq.editing);
    c.draw_text_right(366, xy + 8, &x_txt, if on_x_row { WHITE } else { BLACK }, 1);

    // Row 2: Residual verification (Lft / Rgt / Lft-Rgt=0) or error banner (y = 114..145)
    let ry = BODY_Y + 91;
    let solved = os.eq.solver_msg.starts_with("X = ");
    if solved {
        let (lft, rgt) = if let Some((l, r)) = os.eq.solver_expr.buf.split_once('=') {
            (
                eval_with_x(l, os.eq.solver_x, &os.ctx).ok(),
                eval_with_x(r, os.eq.solver_x, &os.ctx).ok(),
            )
        } else {
            (eval_with_x(&os.eq.solver_expr.buf, os.eq.solver_x, &os.ctx).ok(), Some(0.0))
        };
        let diff = match (lft, rgt) {
            (Some(l), Some(r)) => {
                let d = l - r;
                if d.abs() < 1e-9 { 0.0 } else { d }
            }
            _ => 0.0,
        };
        c.fill_rect(10, ry, 364, 31, ROW_ALT);
        c.stroke_rect(10, ry, 364, 31, CARD_BORDER);
        if let (Some(l), Some(r)) = (lft, rgt) {
            let ls = format!(
                "Lft={}",
                format_f64(if l.abs() < 1e-9 { 0.0 } else { l }, os.setup.display_fmt)
            );
            let rs = format!(
                "Rgt={}",
                format_f64(if r.abs() < 1e-9 { 0.0 } else { r }, os.setup.display_fmt)
            );
            c.draw_text(16, ry + 4, &fit_cell_text(&ls, 170, false), INK_MUTED, 1);
            c.draw_text_right(368, ry + 4, &fit_cell_text(&rs, 170, false), INK_MUTED, 1);
        }
        let residual = format!("Lft-Rgt={}", format_f64(diff, os.setup.display_fmt));
        let res_col = if diff.abs() < 1e-6 { CASIO_GREEN } else { CASIO_ORANGE };
        c.draw_text(16, ry + 18, &residual, res_col, 1);
        c.draw_text_right(368, ry + 18, "S↔D", INK_MUTED, 1);
    } else if !os.eq.solver_msg.is_empty() {
        c.fill_rect(10, ry + 2, 364, 26, WHITE);
        c.stroke_rect(10, ry + 2, 364, 26, CASIO_RED);
        c.fill_rect(10, ry + 2, 3, 26, CASIO_RED);
        c.draw_text(20, ry + 11, &os.eq.solver_msg, CASIO_RED, 1);
    } else {
        c.draw_text(14, ry + 10, "Enter Eq & guess X, press F6 [SOLV]", INK_MUTED, 1);
    }

    // Bottom-right Natural Display box (exact stacked fraction/surd preview when solved!)
    if on_x_row && os.eq.editing {
        draw_bottom_editor(c, "X=", &os.eq.edit.buf, os.eq.edit.cursor, os.setup.math_io);
    } else {
        let dec = format_f64(os.eq.solver_x, os.setup.display_fmt);
        let mixed = os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac);
        let exact_opt = if solved && os.setup.math_io {
            exact_real_math(os.eq.solver_x, mixed)
        } else {
            None
        };
        let has_exact = exact_opt.as_deref().is_some_and(|m| m != dec);
        let math_opt = if !os.eq.sol_decimal { exact_opt } else { None };
        let tag = if solved { sol_mode_tag(os, has_exact) } else { Some("Init") };
        draw_bottom_preview(c, "X", tag, &dec, math_opt.as_deref());
    }

    draw_softkey_bar(
        c,
        &[
            SoftKey::action("CLR"),
            SoftKey::action("="),
            SoftKey::action("X"),
            None,
            None,
            SoftKey::selected("SOLV"),
        ],
    );
}

fn sol_mode_tag(os: &Cg50Os, has_distinct_exact: bool) -> Option<&'static str> {
    if !has_distinct_exact {
        return None;
    }
    if !os.setup.math_io || os.eq.sol_decimal {
        Some("Dec")
    } else if os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac) {
        Some("ab/c")
    } else {
        Some("Exact")
    }
}

fn draw_status_card(c: &mut Canvas, title: &str, subtitle: &str, accent: Rgba) {
    let (x, y, w, h) = (18, BODY_Y + 46, 348, 56);
    c.fill_rect(x, y, w, h, WHITE);
    c.stroke_rect(x, y, w, h, CARD_BORDER);
    c.fill_rect(x, y, 4, h, accent);
    c.draw_text(x + 16, y + 12, title, accent, 2);
    c.draw_text(x + 16, y + 36, subtitle, INK_MUTED, 1);
}

fn draw_bottom_editor(c: &mut Canvas, label: &str, buf: &str, cursor: usize, math_io: bool) {
    let y = SOFTKEY_Y - 40;
    c.fill_rect(6, y, 372, 38, WHITE);
    c.stroke_rect(6, y, 372, 38, CASIO_BLUE);
    c.fill_rect(6, y, 372, 2, CASIO_BLUE);
    c.draw_text(12, y + 7, label, CASIO_BLUE_DARK, 1);
    c.draw_text(12, y + 22, "Edit", INK_MUTED, 1);

    let left_lim = 54;
    let right_x = 370;
    let max_w = right_x - left_lim;
    if math_io || has_math_frac(buf) {
        let mut scale = 2;
        let mut w = estimate_math_width(buf, scale);
        if w > max_w - 8 {
            scale = 1;
            w = estimate_math_width(buf, scale);
        }
        let x0 = if w < max_w - 6 { right_x - w - 4 } else { left_lim };
        draw_math_line(c, x0, y + 20, right_x - x0, buf, Some(cursor), scale, BLACK, CASIO_BLUE);
    } else {
        let mut scale = 2;
        let mut w = Canvas::measure_text(buf, scale);
        if w > max_w - 8 {
            scale = 1;
            w = Canvas::measure_text(buf, scale);
        }
        let x0 = if w < max_w - 6 { right_x - w - 4 } else { left_lim };
        draw_math_line(c, x0, y + 20, right_x - x0, buf, Some(cursor), scale, BLACK, CASIO_BLUE);
    }
}

fn draw_bottom_preview(
    c: &mut Canvas,
    label: &str,
    sub_tag: Option<&str>,
    dec: &str,
    math_expr: Option<&str>,
) {
    let y = SOFTKEY_Y - 40;
    c.fill_rect(6, y, 372, 38, WHITE);
    c.stroke_rect(6, y, 372, 38, SOFTKEY_BORDER);
    c.fill_rect(6, y, 372, 2, CASIO_BLUE);
    c.draw_text(12, y + 7, label, CASIO_BLUE_DARK, 1);
    if let Some(tag) = sub_tag {
        c.draw_text(12, y + 22, tag, INK_MUTED, 1);
    }
    let avail_w = 312;
    if let Some(m) = math_expr {
        let scale = if estimate_math_width(m, 2) > avail_w { 1 } else { 2 };
        draw_math_right(c, 370, y + 20, m, scale, BLACK);
    } else if Canvas::measure_text(dec, 2) <= avail_w {
        c.draw_text_right(370, y + 12, dec, BLACK, 2);
    } else {
        let fit = fit_cell_text(dec, avail_w, false);
        c.draw_text_right(370, y + 16, &fit, BLACK, 1);
    }
}
