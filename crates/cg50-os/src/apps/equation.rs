use sh7305_core::KeyId;
use crate::math::{eval_readonly, format_f64, solve_linear_system, solve_numeric, solve_polynomial, solve_polynomial_exact, Value};
use crate::os::app_states::EqView;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub use super::equation_render::render_equation;

fn parse_coeff(buf: &str, os: &Cg50Os) -> Option<f64> {
    let s = buf.trim();
    if let Ok(v) = s.parse::<f64>() { return Some(v); }
    match eval_readonly(s, &os.ctx).ok()? {
        Value::Exact(r) => Some(r.to_f64()),
        Value::Real(x) if x.is_finite() => Some(x),
        _ => None,
    }
}

fn recompute_poly(os: &mut Cg50Os) {
    let mixed = os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac);
    os.eq.poly_sol = solve_polynomial(&os.eq.poly_c).map_err(|e| e.into());
    os.eq.poly_exact = solve_polynomial_exact(&os.eq.poly_c, mixed, os.setup.display_fmt).map_err(|e| e.into());
}

pub fn handle_eq_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    match os.eq.view {
        EqView::Menu => match key {
            KeyId::F1 | KeyId::Key1 => { os.eq.view = EqView::SimlEdit; os.eq.row = 0; os.eq.col = 0; os.eq.editing = false; }
            KeyId::F2 | KeyId::Key2 => { os.eq.view = EqView::PolyEdit; os.eq.col = 0; os.eq.editing = false; }
            KeyId::F3 | KeyId::Key3 => { os.eq.view = EqView::Solver; os.eq.editing = false; }
            _ => {}
        },
        EqView::SimlEdit => handle_siml(os, key, shift, alpha),
        EqView::SimlSol => handle_sol_nav(os, key, shift, alpha, false),
        EqView::PolyEdit => handle_poly(os, key, shift, alpha),
        EqView::PolySol => handle_sol_nav(os, key, shift, alpha, true),
        EqView::Solver => match key {
            KeyId::Exit => os.eq.view = EqView::Menu, KeyId::Del => os.eq.solver_expr.backspace(),
            KeyId::AcOn => os.eq.solver_expr.clear(),
            KeyId::Left => os.eq.solver_expr.move_left(), KeyId::Right => os.eq.solver_expr.move_right(),
            KeyId::F6 | KeyId::Exe => match solve_numeric(&os.eq.solver_expr.buf, os.eq.solver_x, &os.ctx) {
                Ok(x) => { os.eq.solver_x = x; os.ctx.vars[23] = x; os.eq.solver_msg = format!("X = {}", format_f64(x, os.setup.display_fmt)); }
                Err(e) => os.eq.solver_msg = e.into(),
            },
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.solver_expr.insert_str(tok); },
        },
    }
}

fn handle_sol_nav(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool, is_poly: bool) {
    let count = if is_poly {
        os.eq.poly_exact.as_ref().map(|v| v.len()).unwrap_or(0)
    } else {
        os.eq.siml_sol.as_ref().map(|v| v.len()).unwrap_or(0)
    };
    match key {
        KeyId::Exit | KeyId::F1 | KeyId::F6 => { os.eq.view = if is_poly { EqView::PolyEdit } else { EqView::SimlEdit }; }
        KeyId::Up if count > 0 => os.eq.sol_sel = (os.eq.sol_sel + count - 1) % count,
        KeyId::Down if count > 0 => os.eq.sol_sel = (os.eq.sol_sel + 1) % count,
        KeyId::Sd if !alpha => {
            if shift {
                let cur = os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac);
                os.eq.sol_mixed = Some(!cur);
                os.eq.sol_decimal = false;
                if is_poly { recompute_poly(os); }
            } else {
                os.eq.sol_decimal = !os.eq.sol_decimal;
            }
        }
        _ => {}
    }
}

fn handle_siml(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let n = os.eq.siml_n;
    if os.eq.editing {
        match key {
            KeyId::Exit => os.eq.editing = false,
            KeyId::Del => os.eq.edit.backspace(),
            KeyId::AcOn => os.eq.edit.clear(),
            KeyId::Exe => {
                if let Some(v) = parse_coeff(&os.eq.edit.buf, os) {
                    if os.eq.col < n { os.eq.siml_a[os.eq.row][os.eq.col] = v; } else { os.eq.siml_b[os.eq.row] = v; }
                }
                os.eq.editing = false;
                os.eq.col = (os.eq.col + 1) % (n + 1);
                if os.eq.col == 0 { os.eq.row = (os.eq.row + 1) % n; }
            }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.edit.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::Exit | KeyId::F6 => os.eq.view = EqView::Menu,
        KeyId::Up => os.eq.row = (os.eq.row + n - 1) % n,
        KeyId::Down => os.eq.row = (os.eq.row + 1) % n,
        KeyId::Left => os.eq.col = (os.eq.col + n) % (n + 1),
        KeyId::Right => os.eq.col = (os.eq.col + 1) % (n + 1),
        KeyId::F1 | KeyId::Exe => {
            os.eq.siml_sol = solve_linear_system(&os.eq.siml_a, &os.eq.siml_b).map_err(|e| e.into());
            os.eq.sol_sel = 0; os.eq.sol_decimal = false; os.eq.sol_mixed = None;
            os.eq.view = EqView::SimlSol;
        }
        KeyId::F2 => { for r in &mut os.eq.siml_a { r.fill(0.0); } os.eq.siml_b.fill(0.0); os.eq.row = 0; os.eq.col = 0; }
        KeyId::F3 => { os.eq.siml_n = 2; os.eq.siml_a = vec![vec![2.0, 1.0], vec![1.0, -1.0]]; os.eq.siml_b = vec![5.0, 1.0]; os.eq.row = 0; os.eq.col = 0; }
        KeyId::F4 => { os.eq.siml_n = 3; os.eq.siml_a = vec![vec![1.0, 1.0, 1.0], vec![2.0, -1.0, 1.0], vec![1.0, 2.0, -1.0]]; os.eq.siml_b = vec![6.0, 3.0, 2.0]; os.eq.row = 0; os.eq.col = 0; }
        _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.edit.set(tok); os.eq.editing = true; },
    }
}

fn handle_poly(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let len = os.eq.poly_deg + 1;
    if os.eq.editing {
        match key {
            KeyId::Exit => os.eq.editing = false,
            KeyId::Del => os.eq.edit.backspace(),
            KeyId::AcOn => os.eq.edit.clear(),
            KeyId::Exe => {
                if let Some(v) = parse_coeff(&os.eq.edit.buf, os) { os.eq.poly_c[os.eq.col] = v; }
                os.eq.editing = false;
                os.eq.col = (os.eq.col + 1) % len;
            }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.edit.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::Exit | KeyId::F6 => os.eq.view = EqView::Menu,
        KeyId::Left => os.eq.col = (os.eq.col + len - 1) % len,
        KeyId::Right => os.eq.col = (os.eq.col + 1) % len,
        KeyId::F1 | KeyId::Exe => {
            os.eq.sol_sel = 0; os.eq.sol_decimal = false; os.eq.sol_mixed = None;
            recompute_poly(os);
            os.eq.view = EqView::PolySol;
        }
        KeyId::F2 => { os.eq.poly_c.fill(0.0); os.eq.col = 0; }
        KeyId::F3 => { os.eq.poly_deg = 2; os.eq.poly_c = vec![1.0, -3.0, 2.0]; os.eq.col = 0; }
        KeyId::F4 => { os.eq.poly_deg = 3; os.eq.poly_c = vec![1.0, -6.0, 11.0, -6.0]; os.eq.col = 0; }
        KeyId::F5 => { os.eq.poly_deg = 4; os.eq.poly_c = vec![1.0, 0.0, -5.0, 0.0, 4.0]; os.eq.col = 0; }
        _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.eq.edit.set(tok); os.eq.editing = true; },
    }
}
