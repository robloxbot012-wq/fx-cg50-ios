use cg50_os::display::{draw_app_icon, draw_softkey_bar, draw_status_bar, AngleUnit, AppId, Canvas, SoftKey, StatusBarState, WHITE};
use cg50_os::math::*;

#[test]
fn display_renders_menu_chrome_and_icons() {
    let mut canvas = Canvas::new();
    canvas.clear(WHITE);
    draw_status_bar(&mut canvas, &StatusBarState {
        shift: true, alpha: false, alpha_lock: false, math_io: true,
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
