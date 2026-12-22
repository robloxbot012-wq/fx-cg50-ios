use cg50_os::display::{draw_app_icon, draw_softkey_bar, draw_status_bar, AngleUnit, AppId, Canvas, SoftKey, StatusBarState, WHITE};
use cg50_os::math::*;

#[test]
fn display_renders_menu_chrome_and_icons() {
    let mut canvas = Canvas::new();
    canvas.clear(WHITE);
    draw_status_bar(&mut canvas, &StatusBarState {
        shift: true, alpha: false, alpha_lock: false, math_io: true, mixed_frac: false,
        angle: AngleUnit::Deg, display_label: "Norm1".into(), complex: false, title: "Main Menu".into(),
    });
    for (i, app) in AppId::ALL.iter().enumerate() {
        draw_app_icon(&mut canvas, *app, 12 + ((i % 4) as i32) * 92, 30 + ((i / 4) as i32) * 53, i == 0);
    }
    draw_softkey_bar(&mut canvas, &[SoftKey::folder("JUMP"), SoftKey::action("DEL"), SoftKey::folder("MAT"), SoftKey::folder("MATH"), None, SoftKey::action("DRAW")]);
    assert!(canvas.pixels.iter().any(|&b| b != 255));
}

#[test]
fn rational_implicit_mul_trig_and_complex_work() {
    let mut ctx = EvalContext::default();
    let v = eval_expr("1⌟3+1⌟6", &mut ctx).unwrap();
    assert_eq!(format_value(&v, false, false, DisplayFormat::Norm1), "1⌟2");
    assert_eq!(format_value(&v, false, true, DisplayFormat::Norm1), "0.5");

    let s = eval_expr("2sin(30)+3^2", &mut ctx).unwrap();
    assert!((eval_with_x("2X+1", 4.0, &ctx).unwrap() - 9.0).abs() < 1e-9);
    assert_eq!(format_value(&s, false, true, DisplayFormat::Norm1), "10");

    let c = eval_expr("(2+3i)(1-i)", &mut ctx).unwrap();
    assert_eq!(format_value(&c, false, true, DisplayFormat::Norm1), "5+i");

    let _ = eval_expr("5→A", &mut ctx).unwrap();
    let a = eval_expr("2A+Ans", &mut ctx).unwrap();
    assert_eq!(format_value(&a, false, true, DisplayFormat::Norm1), "15");
}

#[test]
fn matrix_solvers_gsolve_and_stats_work() {
    let mut m = Matrix::zeros(2, 2);
    m.data = vec![4.0, 7.0, 2.0, 6.0];
    assert!((m.det().unwrap() - 10.0).abs() < 1e-9);
    let id = m.mul(&m.inverse().unwrap()).unwrap();
    assert!((id.get(0, 0) - 1.0).abs() < 1e-9 && id.get(0, 1).abs() < 1e-9);

    let lin = solve_linear_system(&[vec![2.0, 1.0], vec![1.0, -1.0]], &[5.0, 1.0]).unwrap();
    assert!((lin[0] - 2.0).abs() < 1e-9 && (lin[1] - 1.0).abs() < 1e-9);

    let poly = solve_polynomial(&[1.0, -3.0, 2.0]).unwrap();
    assert!((poly[0].0 - 2.0).abs() < 1e-9 && (poly[1].0 - 1.0).abs() < 1e-9);

    let mut ctx = EvalContext::default();
    ctx.angle = AngleUnit::Rad;
    let roots = find_roots("X^2-4", -5.0, 5.0, &ctx);
    assert_eq!(roots.len(), 2);
    assert!((definite_integral("X^2", 0.0, 3.0, &ctx).unwrap() - 9.0).abs() < 1e-6);

    let st = compute_one_var(&[2.0, 4.0, 6.0, 8.0]).unwrap();
    assert!((st.mean - 5.0).abs() < 1e-9 && (st.med - 5.0).abs() < 1e-9);
    let lr = compute_linear_reg(&[1.0, 2.0, 3.0], &[3.0, 5.0, 7.0]).unwrap();
    assert!((lr.a - 2.0).abs() < 1e-9 && (lr.b - 1.0).abs() < 1e-9);
}

#[test]
fn math_io_stacked_fractions_parse_edit_and_render() {
    let mut ctx = EvalContext::default();
    let v1 = eval_expr("⟦1+2⟨3+4⟧+⟦1⟩3⟨4⟧", &mut ctx).unwrap();
    // 3/7 + 7/4 = 61/28
    assert_eq!(format_value(&v1, false, false, DisplayFormat::Norm1), "61⌟28");
    assert_eq!(format_value(&v1, true, false, DisplayFormat::Norm1), "2⌟5⌟28");

    let frac = cg50_os::display::extract_fraction(&v1, true, false).unwrap();
    assert!(!frac.neg);
    assert_eq!(frac.whole.as_deref(), Some("2"));
    assert_eq!(frac.num, "5");
    assert_eq!(frac.den, "28");

    let mut canvas = Canvas::new();
    canvas.clear(WHITE);
    cg50_os::display::draw_fraction_right(&mut canvas, 374, 46, &frac, cg50_os::display::CASIO_BLUE_DARK);
    // Verify horizontal vinculum bar pixels are drawn at y = 45
    let bar_px = (320..374).filter(|&x| canvas.pixels[((45 * 384 + x) * 4) as usize] != 255).count();
    assert!(bar_px >= 14, "expected horizontal fraction bar pixels, got {bar_px}");

    // Verify Casio key input: "7" -> Frac -> "4" -> EXE -> stacked fraction, SHIFT+SD toggles mixed
    use sh7305_core::{HostWallClock, KeyId};
    let mut os = cg50_os::Cg50Os::new(HostWallClock::default());
    let tap = |os: &mut cg50_os::Cg50Os, k: KeyId| {
        os.set_key(k, true); os.set_key(k, false); os.step_frame();
    };
    tap(&mut os, KeyId::Exe); // Open Run-Matrix
    tap(&mut os, KeyId::Key7);
    tap(&mut os, KeyId::Frac);
    tap(&mut os, KeyId::Key4);
    assert_eq!(os.run.input.buf, "⟦7⟨4⟧");
    tap(&mut os, KeyId::Exe);
    assert_eq!(os.run.history.len(), 1);
    assert_eq!(os.run.history[0].mixed_override, None);
    tap(&mut os, KeyId::Shift);
    tap(&mut os, KeyId::Sd);
    assert_eq!(os.run.history[0].mixed_override, Some(true));
}

#[test]
fn casio_exact_polynomial_surds_and_run_matrix_outputs() {
    let fmt = DisplayFormat::Norm1;
    let r_sqrt2 = solve_polynomial_exact(&[1.0, 0.0, -2.0], false, fmt).unwrap();
    assert_eq!(r_sqrt2[0].math_str, "√2");
    assert_eq!(r_sqrt2[1].math_str, "-√2");

    let r_golden = solve_polynomial_exact(&[1.0, -1.0, -1.0], false, fmt).unwrap();
    assert_eq!(r_golden[0].math_str, "⟦1+√5⟨2⟧");
    assert_eq!(r_golden[1].math_str, "⟦1-√5⟨2⟧");

    let r_cplx = solve_polynomial_exact(&[1.0, 1.0, 1.0], false, fmt).unwrap();
    assert_eq!(r_cplx[0].math_str, "-⟦1⟨2⟧+⟦√3⟨2⟧i");
    assert_eq!(r_cplx[1].math_str, "-⟦1⟨2⟧-⟦√3⟨2⟧i");

    let r_double = solve_polynomial_exact(&[1.0, -2.0, 1.0], false, fmt).unwrap();
    assert_eq!(r_double.len(), 1);
    assert_eq!(r_double[0].math_str, "1");

    let r_frac = solve_polynomial_exact(&[2.0, -3.0, 1.0], false, fmt).unwrap();
    assert_eq!(r_frac[0].math_str, "1");
    assert_eq!(r_frac[1].math_str, "⟦1⟨2⟧");

    assert_eq!(exact_real_math(8.0_f64.sqrt(), false).as_deref(), Some("2√2"));
    assert_eq!(exact_real_math(std::f64::consts::FRAC_1_SQRT_2, false).as_deref(), Some("⟦√2⟨2⟧"));
    assert_eq!(exact_real_math(3.0 * std::f64::consts::PI / 4.0, false).as_deref(), Some("⟦3π⟨4⟧"));

    use sh7305_core::{HostWallClock, KeyId};
    let mut os = cg50_os::Cg50Os::new(HostWallClock::default());
    let tap = |os: &mut cg50_os::Cg50Os, k: KeyId| { os.set_key(k, true); os.set_key(k, false); os.step_frame(); };
    tap(&mut os, KeyId::Xot); // Open Equation [A]
    tap(&mut os, KeyId::F2);  // Polynomial
    tap(&mut os, KeyId::F1);  // SOLV default X^2 - 3X + 2 = 0
    assert_eq!(os.eq.sol_sel, 0);
    tap(&mut os, KeyId::Down);
    assert_eq!(os.eq.sol_sel, 1);
    tap(&mut os, KeyId::Sd);
    assert!(os.eq.sol_decimal);
}
