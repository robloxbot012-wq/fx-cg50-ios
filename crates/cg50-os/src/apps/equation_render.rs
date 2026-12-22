use crate::display::*;
use crate::math::{exact_real_math, format_f64, ExactRoot};
use crate::os::app_states::EqView;
use crate::os::Cg50Os;

pub fn render_equation(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    match os.eq.view {
        EqView::Menu => render_menu(c),
        EqView::SimlEdit => render_siml_edit(os, c),
        EqView::SimlSol => render_siml_sol(os, c),
        EqView::PolyEdit => render_poly_edit(os, c),
        EqView::PolySol => render_poly_sol(os, c),
        EqView::Solver => render_solver(os, c),
    }
}

fn render_menu(c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, 22, ROW_ALT);
    c.fill_rect(0, BODY_Y + 22, 384, 1, CARD_BORDER);
    c.draw_text(12, BODY_Y + 7, "Select Equation Type", CASIO_BLUE_DARK, 1);
    let items = [
        ("F1", "Simultaneous", "anX+bnY=cn"),
        ("F2", "Polynomial", "aX²+bX+c=0"),
        ("F3", "Solver", "f(X)=0"),
    ];
    for (i, (fk, name, sub)) in items.iter().enumerate() {
        let y = BODY_Y + 34 + (i as i32) * 34;
        c.fill_rect(14, y, 28, 20, CASIO_BLUE_DARK);
        c.draw_text_centered(28, y + 6, fk, WHITE, 1);
        c.draw_text(52, y + 6, name, BLACK, 1);
        c.draw_text_right(368, y + 6, sub, INK_MUTED, 1);
        c.fill_rect(14, y + 26, 356, 1, GRID_LIGHT);
    }
    draw_softkey_bar(c, &[SoftKey::action("SIML"), SoftKey::action("POLY"), SoftKey::action("SOLV"), None, None, None]);
}

fn poly_formula(deg: usize) -> &'static str {
    match deg {
        2 => "aX²+bX+c=0",
        3 => "aX³+bX²+cX+d=0",
        _ => "aX⁴+bX³+cX²+dX+e=0",
    }
}

fn render_poly_edit(os: &Cg50Os, c: &mut Canvas) {
    let n = os.eq.poly_c.len();
    let names = ["a", "b", "c", "d", "e"];
    c.fill_rect(0, BODY_Y, 384, 22, ROW_ALT);
    c.fill_rect(0, BODY_Y + 22, 384, 1, CARD_BORDER);
    c.draw_text(12, BODY_Y + 7, poly_formula(os.eq.poly_deg), BLACK, 1);
    c.draw_text_right(372, BODY_Y + 7, &format!("Deg {}", os.eq.poly_deg), CASIO_BLUE_DARK, 1);

    let (x0, ty, cw) = (12, BODY_Y + 34, 360 / (n as i32));
    let tw = cw * (n as i32);
    c.stroke_rect(x0, ty, tw + 1, 46, SOFTKEY_BORDER);
    for (col, &v) in os.eq.poly_c.iter().enumerate() {
        let x = x0 + (col as i32) * cw;
        let sel = col == os.eq.col;
        c.fill_rect(x + 1, ty + 1, cw - 1, 19, ROW_ALT);
        c.fill_rect(x, ty, 1, 46, SOFTKEY_BORDER);
        c.fill_rect(x, ty + 20, cw, 1, SOFTKEY_BORDER);
        c.draw_text_centered(x + cw / 2, ty + 6, names[col.min(4)], BLACK, 1);
        c.fill_rect(x + 1, ty + 21, cw - 1, 24, if sel { CASIO_BLUE_DARK } else { WHITE });
        let txt = if sel && os.eq.editing { format!("{}_", os.eq.edit.buf) } else { format_f64(v, os.setup.display_fmt) };
        c.draw_text_right(x + cw - 5, ty + 29, &txt, if sel { WHITE } else { BLACK }, 1);
    }
    let cur_val = os.eq.poly_c[os.eq.col.min(n - 1)];
    let preview = if os.eq.editing { format!("{}_", os.eq.edit.buf) } else { format_f64(cur_val, os.setup.display_fmt) };
    draw_bottom_preview(c, &format!("{}=", names[os.eq.col.min(4)]), &preview, None);
    draw_softkey_bar(c, &[
        SoftKey::selected("SOLV"), SoftKey::action("CLR"),
        SoftKey::action("Deg2"), SoftKey::action("Deg3"), SoftKey::action("Deg4"), SoftKey::action("EXIT"),
    ]);
}

fn render_poly_sol(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, poly_formula(os.eq.poly_deg), BLACK, 1);
    match &os.eq.poly_exact {
        Ok(roots) => {
            let has_cplx = roots.iter().any(|r| r.im.abs() > 1e-10);
            c.draw_text_right(374, BODY_Y + 6, if has_cplx { "a+bi" } else { "Real" }, CASIO_BLUE_DARK, 1);
            let sel = os.eq.sol_sel.min(roots.len().saturating_sub(1));
            draw_sol_table(c, roots, sel);
            if let Some(r) = roots.get(sel) {
                let lbl = if roots.len() == 1 { "X".into() } else { format!("X{}", ["₁", "₂", "₃", "₄"][sel.min(3)]) };
                let show_math = os.setup.math_io && !os.eq.sol_decimal;
                draw_bottom_preview(c, &lbl, &r.dec_str, if show_math { Some(&r.math_str) } else { None });
            }
        }
        Err(e) => c.draw_text(18, BODY_Y + 50, e, CASIO_RED, 2),
    }
    draw_softkey_bar(c, &[SoftKey::action("REPT"), None, None, None, None, SoftKey::action("EXIT")]);
}

fn draw_sol_table(c: &mut Canvas, roots: &[ExactRoot], sel: usize) {
    let (x0, y0, tw, rh) = (10, BODY_Y + 26, 364, 24);
    let rows = roots.len().min(4);
    c.stroke_rect(x0, y0, tw, rh * (rows as i32) + 1, SOFTKEY_BORDER);
    for (i, r) in roots.iter().take(4).enumerate() {
        let y = y0 + (i as i32) * rh;
        let active = i == sel;
        c.fill_rect(x0 + 1, y + 1, 44, rh - 1, ROW_ALT);
        c.fill_rect(x0 + 45, y, 1, rh, SOFTKEY_BORDER);
        c.fill_rect(x0 + 46, y + 1, tw - 47, rh - 1, if active { CASIO_BLUE_DARK } else { WHITE });
        c.fill_rect(x0, y + rh, tw, 1, GRID_LIGHT);
        let lbl = if roots.len() == 1 { "X".into() } else { format!("X{}", ["₁", "₂", "₃", "₄"][i.min(3)]) };
        c.draw_text_centered(x0 + 23, y + 8, &lbl, CASIO_BLUE_DARK, 1);
        c.draw_text_right(x0 + tw - 8, y + 8, &r.dec_str, if active { WHITE } else { BLACK }, 1);
    }
}

fn render_siml_edit(os: &Cg50Os, c: &mut Canvas) {
    let n = os.eq.siml_n;
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, if n == 2 { "anX+bnY=cn" } else { "anX+bnY+cnZ=dn" }, BLACK, 1);
    let cols = if n == 2 { ["a", "b", "c", ""] } else { ["a", "b", "c", "d"] };
    let (x0, y0, cw) = (30, BODY_Y + 26, 344 / ((n + 1) as i32));
    let tw = cw * ((n + 1) as i32);
    c.stroke_rect(x0, y0, tw + 1, 18 + (n as i32) * 26 + 1, SOFTKEY_BORDER);
    for col in 0..=n {
        let x = x0 + (col as i32) * cw;
        c.fill_rect(x + 1, y0 + 1, cw - 1, 17, ROW_ALT);
        c.fill_rect(x, y0, 1, 18 + (n as i32) * 26, SOFTKEY_BORDER);
        c.draw_text_centered(x + cw / 2, y0 + 5, cols[col], BLACK, 1);
    }
    for r in 0..n {
        let y = y0 + 18 + (r as i32) * 26;
        c.fill_rect(x0, y, cw * ((n + 1) as i32), 1, SOFTKEY_BORDER);
        c.draw_text(12, y + 9, &format!("{}", r + 1), INK_MUTED, 1);
        for col in 0..=n {
            let (x, sel) = (x0 + (col as i32) * cw, r == os.eq.row && col == os.eq.col);
            c.fill_rect(x + 1, y + 1, cw - 1, 25, if sel { CASIO_BLUE_DARK } else { WHITE });
            let v = if col < n { os.eq.siml_a[r][col] } else { os.eq.siml_b[r] };
            let txt = if sel && os.eq.editing { format!("{}_", os.eq.edit.buf) } else { format_f64(v, os.setup.display_fmt) };
            c.draw_text_right(x + cw - 5, y + 9, &txt, if sel { WHITE } else { BLACK }, 1);
        }
    }
    let cur = if os.eq.col < n { os.eq.siml_a[os.eq.row][os.eq.col] } else { os.eq.siml_b[os.eq.row] };
    let prev = if os.eq.editing { format!("{}_", os.eq.edit.buf) } else { format_f64(cur, os.setup.display_fmt) };
    draw_bottom_preview(c, &format!("{}{}=", cols[os.eq.col.min(3)], os.eq.row + 1), &prev, None);
    draw_softkey_bar(c, &[SoftKey::selected("SOLV"), SoftKey::action("CLR"), SoftKey::action("2x2"), SoftKey::action("3x3"), None, SoftKey::action("EXIT")]);
}

fn render_siml_sol(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, if os.eq.siml_n == 2 { "anX+bnY=cn" } else { "anX+bnY+cnZ=dn" }, BLACK, 1);
    match &os.eq.siml_sol {
        Ok(sol) => {
            let mixed = os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac);
            let sel = os.eq.sol_sel.min(sol.len().saturating_sub(1));
            let (x0, y0, tw, rh) = (10, BODY_Y + 26, 364, 24);
            c.stroke_rect(x0, y0, tw, rh * (sol.len() as i32) + 1, SOFTKEY_BORDER);
            let vars = ["X", "Y", "Z"];
            for (i, &v) in sol.iter().enumerate() {
                let y = y0 + (i as i32) * rh;
                let active = i == sel;
                c.fill_rect(x0 + 1, y + 1, 44, rh - 1, ROW_ALT);
                c.fill_rect(x0 + 45, y, 1, rh, SOFTKEY_BORDER);
                c.fill_rect(x0 + 46, y + 1, tw - 47, rh - 1, if active { CASIO_BLUE_DARK } else { WHITE });
                c.fill_rect(x0, y + rh, tw, 1, GRID_LIGHT);
                c.draw_text_centered(x0 + 23, y + 8, vars[i.min(2)], CASIO_BLUE_DARK, 1);
                c.draw_text_right(x0 + tw - 8, y + 8, &format_f64(v, os.setup.display_fmt), if active { WHITE } else { BLACK }, 1);
            }
            if let Some(&v) = sol.get(sel) {
                let dec = format_f64(v, os.setup.display_fmt);
                let math_opt = if os.setup.math_io && !os.eq.sol_decimal { exact_real_math(v, mixed) } else { None };
                draw_bottom_preview(c, vars[sel.min(2)], &dec, math_opt.as_deref());
            }
        }
        Err(e) => c.draw_text(18, BODY_Y + 50, e, CASIO_RED, 2),
    }
    draw_softkey_bar(c, &[SoftKey::action("REPT"), None, None, None, None, SoftKey::action("EXIT")]);
}

fn render_solver(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, "Solver", BLACK, 1);
    c.draw_text(12, BODY_Y + 32, "Eq:", CASIO_BLUE_DARK, 1);
    c.fill_rect(40, BODY_Y + 26, 332, 24, WHITE);
    c.stroke_rect(40, BODY_Y + 26, 332, 24, CASIO_BLUE);
    c.draw_text(46, BODY_Y + 34, &format!("{}_", os.eq.solver_expr.buf), BLACK, 1);
    c.fill_rect(10, BODY_Y + 62, 364, 1, GRID_LIGHT);
    if !os.eq.solver_msg.is_empty() {
        c.draw_text(14, BODY_Y + 76, &os.eq.solver_msg, CASIO_BLUE_DARK, 2);
        c.draw_text(14, BODY_Y + 106, "Lft-Rgt=0", INK_MUTED, 1);
    }
    draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::selected("SOLV")]);
}

fn draw_bottom_preview(c: &mut Canvas, label: &str, dec: &str, math_expr: Option<&str>) {
    let y = SOFTKEY_Y - 40;
    c.fill_rect(6, y, 372, 38, WHITE);
    c.stroke_rect(6, y, 372, 38, SOFTKEY_BORDER);
    c.fill_rect(6, y, 372, 2, CASIO_BLUE);
    c.draw_text(12, y + 6, label, INK_MUTED, 1);
    if let Some(m) = math_expr {
        draw_math_right(c, 370, y + 20, m, 2, BLACK);
    } else {
        c.draw_text_right(370, y + 12, dec, BLACK, 2);
    }
}
