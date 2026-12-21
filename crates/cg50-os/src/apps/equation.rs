use sh7305_core::KeyId;
use crate::display::*;
use crate::math::{format_f64, format_value, solve_linear_system, solve_numeric, solve_polynomial, Value};
use crate::os::app_states::EqView;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub fn handle_eq_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    match os.eq.view {
        EqView::Menu => match key {
            KeyId::F1 | KeyId::Key1 => { os.eq.view = EqView::SimlEdit; os.eq.row = 0; os.eq.col = 0; os.eq.editing = false; }
            KeyId::F2 | KeyId::Key2 => { os.eq.view = EqView::PolyEdit; os.eq.col = 0; os.eq.editing = false; }
            KeyId::F3 | KeyId::Key3 => { os.eq.view = EqView::Solver; os.eq.editing = false; }
            _ => {}
        },
        EqView::SimlEdit => handle_siml(os, key, shift, alpha),
        EqView::SimlSol => if matches!(key, KeyId::Exit | KeyId::F1) { os.eq.view = EqView::SimlEdit; },
        EqView::PolyEdit => handle_poly(os, key, shift, alpha),
        EqView::PolySol => if matches!(key, KeyId::Exit | KeyId::F1) { os.eq.view = EqView::PolyEdit; },
        EqView::Solver => match key {
            KeyId::Exit => os.eq.view = EqView::Menu, KeyId::Del => os.eq.solver_expr.backspace(), KeyId::AcOn => os.eq.solver_expr.clear(),
            KeyId::Left => os.eq.solver_expr.move_left(), KeyId::Right => os.eq.solver_expr.move_right(),
            KeyId::F6 | KeyId::Exe => match solve_numeric(&os.eq.solver_expr.buf, os.eq.solver_x, &os.ctx) {
                Ok(x) => { os.eq.solver_x = x; os.ctx.vars[23] = x; os.eq.solver_msg = format!("X = {}", format_f64(x, os.setup.display_fmt)); }
                Err(e) => os.eq.solver_msg = e.into(),
            },
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.solver_expr.insert_str(tok); },
        },
    }
}

fn handle_siml(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let n = os.eq.siml_n;
    if os.eq.editing {
        match key {
            KeyId::Exit => os.eq.editing = false, KeyId::Del => os.eq.edit.backspace(), KeyId::AcOn => os.eq.edit.clear(),
            KeyId::Exe => {
                if let Ok(v) = os.eq.edit.buf.trim().parse::<f64>() {
                    if os.eq.col < n { os.eq.siml_a[os.eq.row][os.eq.col] = v; } else { os.eq.siml_b[os.eq.row] = v; }
                }
                os.eq.editing = false; os.eq.col = (os.eq.col + 1) % (n + 1);
                if os.eq.col == 0 { os.eq.row = (os.eq.row + 1) % n; }
            }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.edit.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::Exit => os.eq.view = EqView::Menu,
        KeyId::Up => os.eq.row = (os.eq.row + n - 1) % n, KeyId::Down => os.eq.row = (os.eq.row + 1) % n,
        KeyId::Left => os.eq.col = (os.eq.col + n) % (n + 1), KeyId::Right => os.eq.col = (os.eq.col + 1) % (n + 1),
        KeyId::F1 | KeyId::Exe => { os.eq.siml_sol = solve_linear_system(&os.eq.siml_a, &os.eq.siml_b).map_err(|e| e.into()); os.eq.view = EqView::SimlSol; }
        KeyId::F2 => { os.eq.siml_n = 2; os.eq.siml_a = vec![vec![2.0, 1.0], vec![1.0, -1.0]]; os.eq.siml_b = vec![5.0, 1.0]; os.eq.row = 0; os.eq.col = 0; }
        KeyId::F3 => { os.eq.siml_n = 3; os.eq.siml_a = vec![vec![1.0, 1.0, 1.0], vec![2.0, -1.0, 1.0], vec![1.0, 2.0, -1.0]]; os.eq.siml_b = vec![6.0, 3.0, 2.0]; os.eq.row = 0; os.eq.col = 0; }
        _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.edit.set(tok); os.eq.editing = true; },
    }
}

fn handle_poly(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let len = os.eq.poly_deg + 1;
    if os.eq.editing {
        match key {
            KeyId::Exit => os.eq.editing = false, KeyId::Del => os.eq.edit.backspace(), KeyId::AcOn => os.eq.edit.clear(),
            KeyId::Exe => { if let Ok(v) = os.eq.edit.buf.trim().parse::<f64>() { os.eq.poly_c[os.eq.col] = v; } os.eq.editing = false; os.eq.col = (os.eq.col + 1) % len; }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.edit.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::Exit => os.eq.view = EqView::Menu,
        KeyId::Left => os.eq.col = (os.eq.col + len - 1) % len, KeyId::Right => os.eq.col = (os.eq.col + 1) % len,
        KeyId::F1 | KeyId::Exe => { os.eq.poly_sol = solve_polynomial(&os.eq.poly_c).map_err(|e| e.into()); os.eq.view = EqView::PolySol; }
        KeyId::F2 => { os.eq.poly_deg = 2; os.eq.poly_c = vec![1.0, -3.0, 2.0]; os.eq.col = 0; }
        KeyId::F3 => { os.eq.poly_deg = 3; os.eq.poly_c = vec![1.0, -6.0, 11.0, -6.0]; os.eq.col = 0; }
        _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.edit.set(tok); os.eq.editing = true; },
    }
}

pub fn render_equation(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    match os.eq.view {
        EqView::Menu => {
            c.draw_text(14, BODY_Y + 12, "Select Equation Type", CASIO_BLUE_DARK, 1);
            c.draw_text(18, BODY_Y + 42, "F1 : Simultaneous (aX+bY=c)", BLACK, 1);
            c.draw_text(18, BODY_Y + 70, "F2 : Polynomial (aX²+bX+c=0)", BLACK, 1);
            c.draw_text(18, BODY_Y + 98, "F3 : Solver (Numeric Root)", BLACK, 1);
            draw_softkey_bar(c, &[SoftKey::action("SIML"), SoftKey::action("POLY"), SoftKey::action("SOLV"), None, None, None]);
        }
        EqView::SimlEdit => {
            let n = os.eq.siml_n;
            c.draw_text(10, BODY_Y + 6, &format!("Simultaneous ({} unknowns)", n), CASIO_BLUE_DARK, 1);
            let cols = if n == 2 { ["a", "b", "c", ""] } else { ["a", "b", "c", "d"] };
            for col in 0..=n { c.draw_text(42 + (col as i32) * 84, BODY_Y + 24, cols[col], INK_MUTED, 1); }
            for r in 0..n {
                let y = BODY_Y + 42 + (r as i32) * 32;
                c.draw_text(10, y + 6, &format!("{}", r + 1), INK_MUTED, 1);
                for col in 0..=n {
                    let (x, sel) = (32 + (col as i32) * 84, r == os.eq.row && col == os.eq.col);
                    c.fill_rect(x, y, 78, 24, if sel { CASIO_BLUE } else { ROW_ALT });
                    let v = if col < n { os.eq.siml_a[r][col] } else { os.eq.siml_b[r] };
                    let txt = if sel && os.eq.editing { format!("{}_", os.eq.edit.buf) } else { format_f64(v, os.setup.display_fmt) };
                    c.draw_text_right(x + 74, y + 7, &txt, if sel { WHITE } else { BLACK }, 1);
                }
            }
            draw_softkey_bar(c, &[SoftKey::selected("SOLV"), SoftKey::action("2x2"), SoftKey::action("3x3"), None, None, SoftKey::action("EXIT")]);
        }
        EqView::SimlSol => {
            c.draw_text(10, BODY_Y + 8, "Simultaneous Solution", CASIO_BLUE_DARK, 1);
            match &os.eq.siml_sol {
                Ok(sol) => for (i, &v) in sol.iter().enumerate() {
                    let var = ["X", "Y", "Z"][i.min(2)];
                    c.draw_text(18, BODY_Y + 34 + (i as i32) * 32, &format!("{} = {}", var, format_value(&Value::Real(v), os.setup.mixed_frac, false, os.setup.display_fmt)), BLACK, 2);
                },
                Err(e) => c.draw_text(18, BODY_Y + 44, e, CASIO_RED, 1),
            }
            draw_softkey_bar(c, &[SoftKey::action("REPT"), None, None, None, None, SoftKey::action("EXIT")]);
        }
        EqView::PolyEdit => {
            c.draw_text(10, BODY_Y + 8, &format!("Polynomial Degree {}", os.eq.poly_deg), CASIO_BLUE_DARK, 1);
            for (col, &v) in os.eq.poly_c.iter().enumerate() {
                let (x, sel) = (18 + (col as i32) * 88, col == os.eq.col);
                let name = ["a", "b", "c", "d"][col.min(3)];
                c.draw_text(x + 28, BODY_Y + 34, name, INK_MUTED, 1);
                c.fill_rect(x, BODY_Y + 52, 82, 26, if sel { CASIO_BLUE } else { ROW_ALT });
                let txt = if sel && os.eq.editing { format!("{}_", os.eq.edit.buf) } else { format_f64(v, os.setup.display_fmt) };
                c.draw_text_right(x + 76, BODY_Y + 60, &txt, if sel { WHITE } else { BLACK }, 1);
            }
            draw_softkey_bar(c, &[SoftKey::selected("SOLV"), SoftKey::action("Deg2"), SoftKey::action("Deg3"), None, None, SoftKey::action("EXIT")]);
        }
        EqView::PolySol => {
            c.draw_text(10, BODY_Y + 8, "Polynomial Roots", CASIO_BLUE_DARK, 1);
            match &os.eq.poly_sol {
                Ok(roots) => for (i, &(re, im)) in roots.iter().enumerate() {
                    let s = format_value(&Value::Complex(re, im), os.setup.mixed_frac, false, os.setup.display_fmt);
                    c.draw_text(16, BODY_Y + 34 + (i as i32) * 32, &format!("X{} = {}", i + 1, s), BLACK, 2);
                },
                Err(e) => c.draw_text(18, BODY_Y + 44, e, CASIO_RED, 1),
            }
            draw_softkey_bar(c, &[SoftKey::action("REPT"), None, None, None, None, SoftKey::action("EXIT")]);
        }
        EqView::Solver => {
            c.draw_text(10, BODY_Y + 10, "Equation Solver (Enter Eq, press EXE)", CASIO_BLUE_DARK, 1);
            c.fill_rect(10, BODY_Y + 34, 364, 30, CASIO_BLUE_LIGHT);
            c.stroke_rect(10, BODY_Y + 34, 364, 30, CASIO_BLUE);
            c.draw_text(16, BODY_Y + 42, &format!("{}_", os.eq.solver_expr.buf), BLACK, 2);
            c.draw_text(16, BODY_Y + 86, &os.eq.solver_msg, CASIO_BLUE_DARK, 2);
            draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::selected("SOLV")]);
        }
    }
}
