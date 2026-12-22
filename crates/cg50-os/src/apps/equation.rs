use sh7305_core::KeyId;
use crate::math::{
    eval_readonly, format_f64, solve_linear_system, solve_numeric, solve_polynomial,
    solve_polynomial_exact, ExactRoot, Value,
};
use crate::os::app_states::EqView;
use crate::os::frac_edit;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub use super::equation_render::render_equation;

pub(super) fn parse_coeff(buf: &str, os: &Cg50Os) -> Option<f64> {
    let s = buf.trim();
    if s.is_empty() {
        return None;
    }
    let norm: String = s.chars().map(|c| if c == '−' { '-' } else { c }).collect();
    if let Ok(v) = norm.parse::<f64>() {
        if v.is_finite() {
            return Some(v);
        }
    }
    match eval_readonly(s, &os.ctx).ok()? {
        Value::Exact(r) => Some(r.to_f64()),
        Value::Real(x) if x.is_finite() => Some(x),
        _ => None,
    }
}

pub(super) fn visible_poly_roots(os: &Cg50Os) -> Result<Vec<&ExactRoot>, &str> {
    match &os.eq.poly_exact {
        Ok(roots) => {
            if os.setup.complex {
                Ok(roots.iter().collect())
            } else {
                Ok(roots.iter().filter(|r| r.im.abs() <= 1e-10).collect())
            }
        }
        Err(e) => Err(e.as_str()),
    }
}

fn recompute_poly(os: &mut Cg50Os) {
    let mixed = os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac);
    os.eq.poly_sol = solve_polynomial(&os.eq.poly_c).map_err(|e| e.into());
    os.eq.poly_exact =
        solve_polynomial_exact(&os.eq.poly_c, mixed, os.setup.display_fmt).map_err(|e| e.into());
}

fn enter_menu_item(os: &mut Cg50Os, idx: usize) {
    match idx % 3 {
        0 => {
            os.eq.view = EqView::SimlEdit;
            os.eq.row = 0;
            os.eq.col = 0;
            os.eq.editing = false;
        }
        1 => {
            os.eq.view = EqView::PolyEdit;
            os.eq.col = 0;
            os.eq.editing = false;
        }
        _ => {
            os.eq.view = EqView::Solver;
            os.eq.row = 0;
            os.eq.editing = false;
        }
    }
}

pub fn handle_eq_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    match os.eq.view {
        EqView::Menu => match key {
            KeyId::F1 | KeyId::Key1 => enter_menu_item(os, 0),
            KeyId::F2 | KeyId::Key2 => enter_menu_item(os, 1),
            KeyId::F3 | KeyId::Key3 => enter_menu_item(os, 2),
            KeyId::Up => os.eq.row = (os.eq.row + 2) % 3,
            KeyId::Down => os.eq.row = (os.eq.row + 1) % 3,
            KeyId::Exe => enter_menu_item(os, os.eq.row % 3),
            _ => {}
        },
        EqView::SimlEdit => handle_siml(os, key, shift, alpha),
        EqView::SimlSol => handle_sol_nav(os, key, shift, alpha, false),
        EqView::PolyEdit => handle_poly(os, key, shift, alpha),
        EqView::PolySol => handle_sol_nav(os, key, shift, alpha, true),
        EqView::Solver => handle_solver(os, key, shift, alpha),
    }
}

fn handle_sol_nav(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool, is_poly: bool) {
    let count = if is_poly {
        visible_poly_roots(os).map(|v| v.len()).unwrap_or(0)
    } else {
        os.eq.siml_sol.as_ref().map(|v| v.len()).unwrap_or(0)
    };
    match key {
        KeyId::Exit | KeyId::F1 | KeyId::F6 => {
            os.eq.view = if is_poly { EqView::PolyEdit } else { EqView::SimlEdit };
        }
        KeyId::F2 if is_poly => {
            os.setup.complex = !os.setup.complex;
            os.sync_ctx_from_setup();
            let new_count = visible_poly_roots(os).map(|v| v.len()).unwrap_or(0);
            if new_count == 0 {
                os.eq.sol_sel = 0;
            } else if os.eq.sol_sel >= new_count {
                os.eq.sol_sel = new_count - 1;
            }
        }
        KeyId::Up if count > 0 => os.eq.sol_sel = (os.eq.sol_sel + count - 1) % count,
        KeyId::Down if count > 0 => os.eq.sol_sel = (os.eq.sol_sel + 1) % count,
        KeyId::Sd if !alpha => {
            if shift {
                let cur = os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac);
                os.eq.sol_mixed = Some(!cur);
                os.eq.sol_decimal = false;
                if is_poly {
                    recompute_poly(os);
                }
            } else {
                os.eq.sol_decimal = !os.eq.sol_decimal;
            }
        }
        _ => {}
    }
}

fn commit_siml_edit(os: &mut Cg50Os) {
    let n = os.eq.siml_n;
    if let Some(v) = parse_coeff(&os.eq.edit.buf, os) {
        if os.eq.col < n {
            os.eq.siml_a[os.eq.row][os.eq.col] = v;
        } else {
            os.eq.siml_b[os.eq.row] = v;
        }
    }
    os.eq.editing = false;
}

fn solve_siml_now(os: &mut Cg50Os) {
    os.eq.siml_sol = solve_linear_system(&os.eq.siml_a, &os.eq.siml_b).map_err(|e| e.into());
    os.eq.sol_sel = 0;
    os.eq.sol_decimal = false;
    os.eq.sol_mixed = None;
    os.eq.view = EqView::SimlSol;
}

fn handle_siml(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let n = os.eq.siml_n;
    if os.eq.editing {
        match key {
            KeyId::Exit => os.eq.editing = false,
            KeyId::Del => frac_edit::backspace_math(&mut os.eq.edit),
            KeyId::AcOn => {
                if os.eq.edit.buf.is_empty() {
                    os.eq.editing = false;
                } else {
                    os.eq.edit.clear();
                }
            }
            KeyId::Left => os.eq.edit.move_left(),
            KeyId::Right => os.eq.edit.move_right(),
            KeyId::Up => {
                if !frac_edit::move_up(&mut os.eq.edit) {
                    commit_siml_edit(os);
                    os.eq.row = (os.eq.row + n - 1) % n;
                }
            }
            KeyId::Down => {
                if !frac_edit::move_down(&mut os.eq.edit) {
                    commit_siml_edit(os);
                    os.eq.row = (os.eq.row + 1) % n;
                }
            }
            KeyId::Frac if !alpha => {
                if os.setup.math_io {
                    frac_edit::insert_fraction(&mut os.eq.edit, shift);
                } else {
                    os.eq.edit.insert_str("⌟");
                }
            }
            KeyId::F1 => {
                commit_siml_edit(os);
                solve_siml_now(os);
            }
            KeyId::Exe => {
                commit_siml_edit(os);
                os.eq.col = (os.eq.col + 1) % (n + 1);
                if os.eq.col == 0 {
                    os.eq.row = (os.eq.row + 1) % n;
                }
            }
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.eq.edit.insert_str(tok);
                }
            }
        }
        return;
    }
    match key {
        KeyId::Exit | KeyId::F6 => {
            os.eq.view = EqView::Menu;
            os.eq.row = 0;
        }
        KeyId::Up => os.eq.row = (os.eq.row + n - 1) % n,
        KeyId::Down => os.eq.row = (os.eq.row + 1) % n,
        KeyId::Left => os.eq.col = (os.eq.col + n) % (n + 1),
        KeyId::Right => os.eq.col = (os.eq.col + 1) % (n + 1),
        KeyId::F1 | KeyId::Exe => solve_siml_now(os),
        KeyId::F2 => {
            for r in &mut os.eq.siml_a {
                r.fill(0.0);
            }
            os.eq.siml_b.fill(0.0);
            os.eq.row = 0;
            os.eq.col = 0;
        }
        KeyId::F3 => {
            os.eq.siml_n = 2;
            os.eq.siml_a = vec![vec![2.0, 1.0], vec![1.0, -1.0]];
            os.eq.siml_b = vec![5.0, 1.0];
            os.eq.row = 0;
            os.eq.col = 0;
        }
        KeyId::F4 => {
            os.eq.siml_n = 3;
            os.eq.siml_a = vec![
                vec![1.0, 1.0, 1.0],
                vec![2.0, -1.0, 1.0],
                vec![1.0, 2.0, -1.0],
            ];
            os.eq.siml_b = vec![6.0, 3.0, 2.0];
            os.eq.row = 0;
            os.eq.col = 0;
        }
        KeyId::Frac if !alpha => {
            os.eq.edit.clear();
            if os.setup.math_io {
                frac_edit::insert_fraction(&mut os.eq.edit, shift);
            } else {
                os.eq.edit.insert_str("⌟");
            }
            os.eq.editing = true;
        }
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                os.eq.edit.set(tok);
                os.eq.editing = true;
            }
        }
    }
}

fn commit_poly_edit(os: &mut Cg50Os) {
    if let Some(v) = parse_coeff(&os.eq.edit.buf, os) {
        if os.eq.col < os.eq.poly_c.len() {
            os.eq.poly_c[os.eq.col] = v;
        }
    }
    os.eq.editing = false;
}

fn solve_poly_now(os: &mut Cg50Os) {
    os.eq.sol_sel = 0;
    os.eq.sol_decimal = false;
    os.eq.sol_mixed = None;
    recompute_poly(os);
    os.eq.view = EqView::PolySol;
}

fn handle_poly(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let len = os.eq.poly_deg + 1;
    if os.eq.editing {
        match key {
            KeyId::Exit => os.eq.editing = false,
            KeyId::Del => frac_edit::backspace_math(&mut os.eq.edit),
            KeyId::AcOn => {
                if os.eq.edit.buf.is_empty() {
                    os.eq.editing = false;
                } else {
                    os.eq.edit.clear();
                }
            }
            KeyId::Left => os.eq.edit.move_left(),
            KeyId::Right => os.eq.edit.move_right(),
            KeyId::Up => {
                let _ = frac_edit::move_up(&mut os.eq.edit);
            }
            KeyId::Down => {
                let _ = frac_edit::move_down(&mut os.eq.edit);
            }
            KeyId::Frac if !alpha => {
                if os.setup.math_io {
                    frac_edit::insert_fraction(&mut os.eq.edit, shift);
                } else {
                    os.eq.edit.insert_str("⌟");
                }
            }
            KeyId::F1 => {
                commit_poly_edit(os);
                solve_poly_now(os);
            }
            KeyId::Exe => {
                commit_poly_edit(os);
                os.eq.col = (os.eq.col + 1) % len;
            }
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.eq.edit.insert_str(tok);
                }
            }
        }
        return;
    }
    match key {
        KeyId::Exit | KeyId::F6 => {
            os.eq.view = EqView::Menu;
            os.eq.row = 1;
        }
        KeyId::Left => os.eq.col = (os.eq.col + len - 1) % len,
        KeyId::Right => os.eq.col = (os.eq.col + 1) % len,
        KeyId::F1 | KeyId::Exe => solve_poly_now(os),
        KeyId::F2 => {
            os.eq.poly_c.fill(0.0);
            os.eq.col = 0;
        }
        KeyId::F3 => {
            os.eq.poly_deg = 2;
            os.eq.poly_c = vec![1.0, -3.0, 2.0];
            os.eq.col = 0;
        }
        KeyId::F4 => {
            os.eq.poly_deg = 3;
            os.eq.poly_c = vec![1.0, -6.0, 11.0, -6.0];
            os.eq.col = 0;
        }
        KeyId::F5 => {
            os.eq.poly_deg = 4;
            os.eq.poly_c = vec![1.0, 0.0, -5.0, 0.0, 4.0];
            os.eq.col = 0;
        }
        KeyId::Frac if !alpha => {
            os.eq.edit.clear();
            if os.setup.math_io {
                frac_edit::insert_fraction(&mut os.eq.edit, shift);
            } else {
                os.eq.edit.insert_str("⌟");
            }
            os.eq.editing = true;
        }
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                os.eq.edit.set(tok);
                os.eq.editing = true;
            }
        }
    }
}

fn run_numeric_solver(os: &mut Cg50Os) {
    match solve_numeric(&os.eq.solver_expr.buf, os.eq.solver_x, &os.ctx) {
        Ok(x) => {
            os.eq.solver_x = x;
            os.ctx.vars[23] = x;
            os.eq.sol_decimal = false;
            os.eq.sol_mixed = None;
            os.eq.solver_msg = format!("X = {}", format_f64(x, os.setup.display_fmt));
        }
        Err(e) => {
            os.eq.solver_msg = e.into();
        }
    }
}

fn handle_solver(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let on_x_row = os.eq.row == 1;
    match key {
        KeyId::Exit => {
            if os.eq.editing {
                os.eq.editing = false;
            } else {
                os.eq.view = EqView::Menu;
                os.eq.row = 2;
            }
        }
        KeyId::Up => {
            if on_x_row {
                if os.eq.editing && frac_edit::move_up(&mut os.eq.edit) {
                    return;
                }
                if os.eq.editing {
                    if let Some(v) = parse_coeff(&os.eq.edit.buf, os) {
                        os.eq.solver_x = v;
                    }
                    os.eq.editing = false;
                }
                os.eq.row = 0;
            } else {
                let _ = frac_edit::move_up(&mut os.eq.solver_expr);
            }
        }
        KeyId::Down => {
            if !on_x_row {
                if !frac_edit::move_down(&mut os.eq.solver_expr) {
                    os.eq.row = 1;
                    os.eq.editing = false;
                }
            } else if os.eq.editing {
                let _ = frac_edit::move_down(&mut os.eq.edit);
            }
        }
        KeyId::Left => {
            if on_x_row {
                if os.eq.editing {
                    os.eq.edit.move_left();
                }
            } else {
                os.eq.solver_expr.move_left();
            }
        }
        KeyId::Right => {
            if on_x_row {
                if os.eq.editing {
                    os.eq.edit.move_right();
                }
            } else {
                os.eq.solver_expr.move_right();
            }
        }
        KeyId::Del => {
            if on_x_row {
                if os.eq.editing {
                    frac_edit::backspace_math(&mut os.eq.edit);
                }
            } else {
                frac_edit::backspace_math(&mut os.eq.solver_expr);
                os.eq.solver_msg.clear();
            }
        }
        KeyId::AcOn => {
            if on_x_row {
                if os.eq.editing {
                    if os.eq.edit.buf.is_empty() {
                        os.eq.editing = false;
                    } else {
                        os.eq.edit.clear();
                    }
                } else {
                    os.eq.solver_x = 0.0;
                    os.eq.solver_msg.clear();
                }
            } else {
                os.eq.solver_expr.clear();
                os.eq.solver_msg.clear();
            }
        }
        KeyId::Frac if !alpha => {
            if on_x_row {
                if !os.eq.editing {
                    os.eq.edit.clear();
                    os.eq.editing = true;
                }
                if os.setup.math_io {
                    frac_edit::insert_fraction(&mut os.eq.edit, shift);
                } else {
                    os.eq.edit.insert_str("⌟");
                }
            } else {
                if os.setup.math_io {
                    frac_edit::insert_fraction(&mut os.eq.solver_expr, shift);
                } else {
                    os.eq.solver_expr.insert_str("⌟");
                }
                os.eq.solver_msg.clear();
            }
        }
        KeyId::Sd if !alpha => {
            if shift {
                let cur = os.eq.sol_mixed.unwrap_or(os.setup.mixed_frac);
                os.eq.sol_mixed = Some(!cur);
                os.eq.sol_decimal = false;
            } else {
                os.eq.sol_decimal = !os.eq.sol_decimal;
            }
        }
        KeyId::F1 => {
            if on_x_row {
                os.eq.editing = false;
                os.eq.solver_x = 0.0;
                os.eq.solver_msg.clear();
            } else {
                os.eq.solver_expr.clear();
                os.eq.solver_msg.clear();
            }
        }
        KeyId::F2 => {
            if !on_x_row {
                os.eq.solver_expr.insert_str("=");
                os.eq.solver_msg.clear();
            }
        }
        KeyId::F3 => {
            if !on_x_row {
                os.eq.solver_expr.insert_str("X");
                os.eq.solver_msg.clear();
            }
        }
        KeyId::F6 => {
            if on_x_row && os.eq.editing {
                if let Some(v) = parse_coeff(&os.eq.edit.buf, os) {
                    os.eq.solver_x = v;
                }
                os.eq.editing = false;
            }
            run_numeric_solver(os);
        }
        KeyId::Exe => {
            if on_x_row && os.eq.editing {
                if let Some(v) = parse_coeff(&os.eq.edit.buf, os) {
                    os.eq.solver_x = v;
                }
                os.eq.editing = false;
                os.eq.solver_msg.clear();
            } else {
                run_numeric_solver(os);
            }
        }
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                if on_x_row {
                    if !os.eq.editing {
                        os.eq.edit.set(tok);
                        os.eq.editing = true;
                    } else {
                        os.eq.edit.insert_str(tok);
                    }
                } else {
                    os.eq.solver_expr.insert_str(tok);
                    os.eq.solver_msg.clear();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sh7305_core::HostWallClock;

    fn tap(os: &mut Cg50Os, k: KeyId) {
        os.set_key(k, true);
        os.set_key(k, false);
        os.step_frame();
    }

    #[test]
    fn poly_edit_accepts_neg_sub_and_fractions_and_f2_cplx_toggles() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Xot); // Equation Menu
        tap(&mut os, KeyId::F2); // PolyEdit

        // Enter a = -1/2 via NEG, 1, FRAC, 2, EXE
        tap(&mut os, KeyId::Neg);
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::Frac);
        tap(&mut os, KeyId::Key2);
        tap(&mut os, KeyId::Exe);
        assert!((os.eq.poly_c[0] - (-0.5)).abs() < 1e-12);

        // Enter b = -1 via SUB, 1, EXE
        tap(&mut os, KeyId::Sub);
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::Exe);
        assert!((os.eq.poly_c[1] - (-1.0)).abs() < 1e-12);

        // Enter c = -1 via NEG, 1, then immediately F1 SOLV (commits active edit!)
        tap(&mut os, KeyId::Neg);
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::F1);
        assert_eq!(os.eq.view, EqView::PolySol);
        assert!((os.eq.poly_c[2] - (-1.0)).abs() < 1e-12);

        // -0.5X^2 - X - 1 = 0 => X^2 + 2X + 2 = 0 => roots -1 +/- i (no real roots)
        assert!(!os.setup.complex);
        assert_eq!(visible_poly_roots(&os).unwrap().len(), 0);

        // F2 CPLX toggles a+bi mode and exposes both complex roots
        tap(&mut os, KeyId::F2);
        assert!(os.setup.complex);
        let roots = visible_poly_roots(&os).unwrap();
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[0].math_str, "-1+i");
        assert_eq!(roots[1].math_str, "-1-i");

        // Down selects X2, S<->D toggles decimal
        tap(&mut os, KeyId::Down);
        assert_eq!(os.eq.sol_sel, 1);
        tap(&mut os, KeyId::Sd);
        assert!(os.eq.sol_decimal);
        tap(&mut os, KeyId::Shift);
        tap(&mut os, KeyId::Sd);
        assert!(!os.eq.sol_decimal);
        assert_eq!(os.eq.sol_mixed, Some(true));
    }

    #[test]
    fn siml_edit_fractions_3x3_and_solver_rational_and_guess_work() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Xot); // Equation Menu
        tap(&mut os, KeyId::F1); // SimlEdit 2x2

        // Edit a1 = 1/2 via leading FRAC, 1, DOWN, 2, EXE
        tap(&mut os, KeyId::Frac);
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::Down);
        tap(&mut os, KeyId::Key2);
        tap(&mut os, KeyId::Exe);
        assert!((os.eq.siml_a[0][0] - 0.5).abs() < 1e-12);

        // Switch to 3x3 and solve default system (1, 2, 3)
        tap(&mut os, KeyId::F4);
        assert_eq!(os.eq.siml_n, 3);
        tap(&mut os, KeyId::F1);
        assert_eq!(os.eq.view, EqView::SimlSol);
        let sol = os.eq.siml_sol.as_ref().unwrap();
        assert!((sol[0] - 1.0).abs() < 1e-9);
        assert!((sol[1] - 2.0).abs() < 1e-9);
        assert!((sol[2] - 3.0).abs() < 1e-9);

        // Return to menu -> Solver
        tap(&mut os, KeyId::Exit);
        tap(&mut os, KeyId::Exit);
        tap(&mut os, KeyId::F3);
        assert_eq!(os.eq.view, EqView::Solver);

        // Move to X= guess row, type -1, solve X^2-2=0 -> -sqrt(2)
        tap(&mut os, KeyId::Down);
        tap(&mut os, KeyId::Neg);
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::F6);
        assert!((os.eq.solver_x - (-2.0_f64.sqrt())).abs() < 1e-9);

        // Move back to Eq:, clear, type 2X-3=0, solve -> 1.5
        tap(&mut os, KeyId::Up);
        tap(&mut os, KeyId::F1);
        tap(&mut os, KeyId::Key2);
        tap(&mut os, KeyId::Xot);
        tap(&mut os, KeyId::Sub);
        tap(&mut os, KeyId::Key3);
        tap(&mut os, KeyId::F2);
        tap(&mut os, KeyId::Key0);
        tap(&mut os, KeyId::F6);
        assert!((os.eq.solver_x - 1.5).abs() < 1e-9);
        assert!(os.eq.solver_msg.starts_with("X = 1.5"));
    }

    #[test]
    fn poly_deg4_table_has_complete_outer_borders() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Xot);
        tap(&mut os, KeyId::F2);
        tap(&mut os, KeyId::F5); // Deg 4
        tap(&mut os, KeyId::F1); // Solve (4 roots)
        let fb = os.framebuffer_rgba();
        let border = crate::display::SOFTKEY_BORDER;
        let px_eq = |x: usize, y: usize| -> bool {
            let off = (y * 384 + x) * 4;
            fb[off..off + 4] == border
        };
        // Table is at x = 10..374, y = 59..148 (BODY_Y=24 + 35 = 59, th = 4*22+1 = 89)
        for x in 10..374 {
            assert!(px_eq(x, 59), "missing top border pixel at x={x}");
            assert!(px_eq(x, 147), "missing bottom border pixel at x={x}");
        }
        for y in 59..148 {
            assert!(px_eq(10, y), "missing left border pixel at y={y}");
            assert!(px_eq(373, y), "missing right border pixel at y={y}");
        }
    }
}

