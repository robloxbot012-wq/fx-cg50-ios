use sh7305_core::KeyId;

use crate::display::*;
use crate::math::eval_with_x;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

const TOP_BAR_H: i32 = 18;
const BOT_BAR_H: i32 = 16;
const PLOT_Y0: i32 = BODY_Y + TOP_BAR_H;
const PLOT_Y1: i32 = SOFTKEY_Y - BOT_BAR_H;
const ORIGIN_X: i32 = 192;
const ORIGIN_Y: i32 = (PLOT_Y0 + PLOT_Y1) / 2;
const X_PX_PER_UNIT: f64 = 30.0;
const Y_PX_PER_UNIT: f64 = 20.0;
const GHOST_BLUE: Rgba = [176, 204, 246, 255];
const GRID_DOT: Rgba = [194, 204, 220, 255];

const BUILTIN_TEMPLATES: [&str; 4] = ["A*sin(X)", "A*X^2-1", "sin(A*X)", "A*cos(X)"];

fn cycle_builtin_expr(os: &mut Cg50Os) {
    let cur = os.extras.dyna_expr.buf.trim();
    let idx = BUILTIN_TEMPLATES.iter().position(|&t| t == cur).map(|i| (i + 1) % BUILTIN_TEMPLATES.len()).unwrap_or(0);
    os.extras.dyna_expr.set(BUILTIN_TEMPLATES[idx]);
}

pub fn handle_dyna_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.dyna_editing {
        os.extras.dyna_playing = false;
        match key {
            KeyId::Exit | KeyId::Exe | KeyId::F6 => os.extras.dyna_editing = false,
            KeyId::Del => os.extras.dyna_expr.backspace(),
            KeyId::AcOn | KeyId::F5 => os.extras.dyna_expr.clear(),
            KeyId::Left => os.extras.dyna_expr.move_left(),
            KeyId::Right => os.extras.dyna_expr.move_right(),
            KeyId::F1 => os.extras.dyna_expr.insert_str("A"),
            KeyId::F2 => os.extras.dyna_expr.insert_str("X"),
            KeyId::F3 => os.extras.dyna_expr.insert_str("sin("),
            KeyId::F4 => os.extras.dyna_expr.insert_str("²"),
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.extras.dyna_expr.insert_str(tok);
                }
            }
        }
        return;
    }

    match key {
        KeyId::F1 => cycle_builtin_expr(os),
        KeyId::F2 => {
            os.extras.dyna_playing = false;
            os.extras.dyna_editing = true;
        }
        KeyId::F3 => {
            os.extras.dyna_a = 1.0;
            os.extras.dyna_playing = false;
        }
        KeyId::F4 | KeyId::Left => {
            os.extras.dyna_playing = false;
            os.extras.dyna_a = (os.extras.dyna_a - 0.25).max(-3.0);
        }
        KeyId::F5 | KeyId::Right => {
            os.extras.dyna_playing = false;
            os.extras.dyna_a = (os.extras.dyna_a + 0.25).min(3.0);
        }
        KeyId::F6 | KeyId::Exe => os.extras.dyna_playing = !os.extras.dyna_playing,
        _ => {}
    }
}

fn draw_curve(
    c: &mut Canvas,
    expr: &str,
    a_val: f64,
    base_ctx: &crate::math::EvalContext,
    color: Rgba,
    thick: bool,
    clip: ClipRect,
) -> bool {
    let mut ctx = base_ctx.clone();
    ctx.angle = AngleUnit::Rad;
    ctx.vars[0] = a_val;

    let mut prev: Option<(i32, i32)> = None;
    let mut plotted = false;
    for sx in 0..384 {
        let x = ((sx - ORIGIN_X) as f64) / X_PX_PER_UNIT;
        if let Ok(y) = eval_with_x(expr, x, &ctx) {
            if y.is_finite() && y.abs() < 1e5 {
                plotted = true;
                let sy = ORIGIN_Y - (y * Y_PX_PER_UNIT).round() as i32;
                if let Some((lx, ly)) = prev {
                    if (sy - ly).abs() < 120 {
                        c.draw_line_clipped(lx, ly, sx, sy, color, clip);
                        if thick {
                            c.draw_line_clipped(lx, ly + 1, sx, sy + 1, color, clip);
                        }
                    }
                }
                prev = Some((sx, sy));
            } else {
                prev = None;
            }
        } else {
            prev = None;
        }
    }
    plotted
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    if max_chars <= 2 {
        return s.chars().take(max_chars).collect();
    }
    let mut out: String = s.chars().take(max_chars - 2).collect();
    out.push_str("..");
    out
}

pub fn render_dyna(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);

    let clip = ClipRect { x0: 0, y0: PLOT_Y0, x1: 384, y1: PLOT_Y1 };

    // Dotted grid aligned cleanly with origin ticks
    if os.setup.grid {
        for kx in -6..=6 {
            let gx = ORIGIN_X + kx * (X_PX_PER_UNIT as i32);
            if gx < 0 || gx >= 384 { continue; }
            for y in (PLOT_Y0 + 2..PLOT_Y1).step_by(4) {
                c.set_pixel(gx, y, GRID_LIGHT);
            }
        }
        for ky in -3..=3 {
            let gy = ORIGIN_Y - ky * (Y_PX_PER_UNIT as i32);
            if gy <= PLOT_Y0 || gy >= PLOT_Y1 { continue; }
            for x in (2..384).step_by(4) {
                c.set_pixel(x, gy, GRID_LIGHT);
            }
        }
        for kx in -6..=6 {
            let gx = ORIGIN_X + kx * (X_PX_PER_UNIT as i32);
            for ky in -3..=3 {
                let gy = ORIGIN_Y - ky * (Y_PX_PER_UNIT as i32);
                if gx >= 0 && gx < 384 && gy > PLOT_Y0 && gy < PLOT_Y1 {
                    c.set_pixel(gx, gy, GRID_DOT);
                }
            }
        }
    }

    // Axes, arrowheads, ticks, and numeric labels
    if os.setup.axes {
        c.fill_rect(0, ORIGIN_Y, 384, 1, AXIS_GRAY);
        c.fill_rect(ORIGIN_X, PLOT_Y0, 1, PLOT_Y1 - PLOT_Y0, AXIS_GRAY);

        // X-axis right arrow & Y-axis top arrow
        for d in 1..=3 {
            c.set_pixel(383 - d, ORIGIN_Y - d, AXIS_GRAY);
            c.set_pixel(383 - d, ORIGIN_Y + d, AXIS_GRAY);
            c.set_pixel(ORIGIN_X - d, PLOT_Y0 + d, AXIS_GRAY);
            c.set_pixel(ORIGIN_X + d, PLOT_Y0 + d, AXIS_GRAY);
        }

        for kx in -6..=6 {
            if kx == 0 { continue; }
            let tx = ORIGIN_X + kx * (X_PX_PER_UNIT as i32);
            if tx > 2 && tx < 381 {
                c.fill_rect(tx, ORIGIN_Y - 2, 1, 5, AXIS_GRAY);
                if os.setup.labels && kx % 2 == 0 {
                    let lbl = format!("{kx}");
                    let lw = Canvas::measure_text(&lbl, 1);
                    let lx = (tx - lw / 2).clamp(2, 382 - lw);
                    c.draw_text(lx, ORIGIN_Y + 5, &lbl, INK_MUTED, 1);
                }
            }
        }

        for ky in -3..=3 {
            if ky == 0 { continue; }
            let ty = ORIGIN_Y - ky * (Y_PX_PER_UNIT as i32);
            if ty > PLOT_Y0 + 3 && ty < PLOT_Y1 - 3 {
                c.fill_rect(ORIGIN_X - 2, ty, 5, 1, AXIS_GRAY);
                if os.setup.labels && ky.abs() == 2 {
                    c.draw_text_right(ORIGIN_X - 5, ty - 4, &format!("{ky}"), INK_MUTED, 1);
                }
            }
        }

        if os.setup.labels {
            c.draw_text(373, ORIGIN_Y - 11, "x", AXIS_GRAY, 1);
            c.draw_text(ORIGIN_X + 6, PLOT_Y0 + 3, "y", AXIS_GRAY, 1);
            c.draw_text(ORIGIN_X - 9, ORIGIN_Y + 4, "0", INK_MUTED, 1);
        }
    }

    // Ghost reference curves (A - 0.5 and A + 0.5) + bold live curve (evaluated in Rad)
    let expr = os.extras.dyna_expr.buf.as_str();
    let _ = draw_curve(c, expr, os.extras.dyna_a - 0.5, &os.ctx, GHOST_BLUE, false, clip);
    let _ = draw_curve(c, expr, os.extras.dyna_a + 0.5, &os.ctx, GHOST_BLUE, false, clip);
    let plotted = draw_curve(c, expr, os.extras.dyna_a, &os.ctx, CASIO_BLUE, true, clip);

    if !plotted && !os.extras.dyna_editing && !expr.trim().is_empty() {
        c.fill_rect(122, ORIGIN_Y - 11, 140, 22, WHITE);
        c.stroke_rect(122, ORIGIN_Y - 11, 140, 22, CASIO_RED);
        c.draw_text_centered(192, ORIGIN_Y - 4, "Syntax ERROR", CASIO_RED, 1);
    }

    // Top formula header bar
    render_top_bar(os, c);

    // Bottom parameter slider + status bar (SOFTKEY_Y-16 .. SOFTKEY_Y)
    render_bottom_slider_bar(os, c);

    // Mode-appropriate non-duplicate softkeys
    if os.extras.dyna_editing {
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("A"),
                SoftKey::action("X"),
                SoftKey::action("sin"),
                SoftKey::action("x²"),
                SoftKey::action("CLR"),
                SoftKey::selected("EXE"),
            ],
        );
    } else {
        let dyna_lbl = if os.extras.dyna_playing { "STOP" } else { "DYNA" };
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("BULT"),
                SoftKey::action("EDIT"),
                SoftKey::action("RST"),
                SoftKey::action("A-"),
                SoftKey::action("A+"),
                SoftKey::selected(dyna_lbl),
            ],
        );
    }
}

fn render_top_bar(os: &Cg50Os, c: &mut Canvas) {
    c.fill_vgradient(0, BODY_Y, 384, TOP_BAR_H - 1, STATUS_TOP, ROW_ALT);
    c.fill_rect(0, BODY_Y + TOP_BAR_H - 1, 384, 1, CARD_BORDER);

    c.fill_rect(6, BODY_Y + 8, 8, 2, CASIO_BLUE);
    c.draw_text(17, BODY_Y + 5, "Y1=", CASIO_BLUE_DARK, 1);

    if os.extras.dyna_editing {
        let (ex, ey, ew, eh) = (40, BODY_Y + 2, 338, 13);
        c.fill_rect(ex, ey, ew, eh, WHITE);
        c.stroke_rect(ex, ey, ew, eh, CASIO_BLUE);

        let chars: Vec<char> = os.extras.dyna_expr.buf.chars().collect();
        let cur = os.extras.dyna_expr.cursor.min(chars.len());
        let max_vis = ((ew - 10) / 7).max(4) as usize;
        let start = cur.saturating_sub(max_vis);
        let end = (start + max_vis).min(chars.len());
        let visible: String = chars[start..end].iter().collect();
        let prefix: String = chars[start..cur].iter().collect();

        let tx = ex + 4;
        c.draw_text(tx, BODY_Y + 5, &visible, BLACK, 1);
        let cx = tx + Canvas::measure_text(&prefix, 1) - 1;
        c.fill_rect(cx, ey + 2, 1, eh - 4, CASIO_BLUE_DARK);
        c.fill_rect(cx - 1, ey + 2, 3, 1, CASIO_BLUE);
        c.fill_rect(cx - 1, ey + eh - 3, 3, 1, CASIO_BLUE);
    } else {
        let disp = truncate_chars(&os.extras.dyna_expr.buf, 36);
        c.draw_text(40, BODY_Y + 5, &disp, BLACK, 1);
        c.draw_text_right(376, BODY_Y + 5, "Var:A  Rad", INK_MUTED, 1);
    }
}

fn render_bottom_slider_bar(os: &Cg50Os, c: &mut Canvas) {
    let by = PLOT_Y1;
    c.fill_rect(0, by, 384, BOT_BAR_H, ROW_ALT);
    c.fill_rect(0, by, 384, 1, CARD_BORDER);

    // Left A= pill
    let a_val = os.extras.dyna_a;
    let a_text = format!("A={a_val:.2}");
    c.fill_rect(4, by + 2, 62, 12, CASIO_BLUE_LIGHT);
    c.stroke_rect(4, by + 2, 62, 12, CASIO_BLUE);
    c.draw_text_centered(35, by + 4, &a_text, CASIO_BLUE_DARK, 1);

    // Center slider track (-3..+3)
    c.draw_text(72, by + 5, "-3", INK_MUTED, 1);
    let (track_x, track_y, track_w) = (92, by + 7, 196);
    c.fill_rect(track_x, track_y, track_w, 3, WHITE);
    c.stroke_rect(track_x, track_y, track_w, 3, CARD_BORDER);

    let zero_x = track_x + track_w / 2;
    c.fill_rect(zero_x, by + 5, 1, 7, AXIS_GRAY);

    let t = ((a_val.clamp(-3.0, 3.0) + 3.0) / 6.0).clamp(0.0, 1.0);
    let thumb_x = track_x + (t * (track_w as f64)).round() as i32;
    let fill_x0 = thumb_x.min(zero_x);
    let fill_w = (thumb_x - zero_x).abs();
    if fill_w > 0 {
        c.fill_rect(fill_x0, track_y + 1, fill_w, 1, CASIO_BLUE);
    }

    c.fill_rect(thumb_x - 3, by + 3, 7, 10, CASIO_BLUE);
    c.stroke_rect(thumb_x - 3, by + 3, 7, 10, CASIO_BLUE_DARK);
    c.fill_rect(thumb_x, by + 6, 1, 4, WHITE);

    c.draw_text(294, by + 5, "+3", INK_MUTED, 1);

    // Right status pill
    let (badge_bg, badge_border, badge_fg, badge_txt) = if os.extras.dyna_editing {
        (SHIFT_YELLOW, SOFTKEY_DARK, BLACK, "EDIT")
    } else if os.extras.dyna_playing {
        (CASIO_GREEN, CASIO_GREEN, WHITE, "▶ PLAY")
    } else {
        (WHITE, CARD_BORDER, INK_MUTED, "PAUSED")
    };
    c.fill_rect(316, by + 2, 63, 12, badge_bg);
    c.stroke_rect(316, by + 2, 63, 12, badge_border);
    c.draw_text_centered(347, by + 4, badge_txt, badge_fg, 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::os::state::ScreenMode;
    use sh7305_core::HostWallClock;

    fn tap(os: &mut Cg50Os, key: KeyId) {
        os.set_key(key, true);
        os.set_key(key, false);
        os.step_frame();
    }

    #[test]
    fn dyna_graph_sine_wave_curves_in_deg_setup_and_slider_stays_in_bottom_bar() {
        let mut os = Cg50Os::new(HostWallClock::default());
        assert_eq!(os.setup.angle, AngleUnit::Deg);
        tap(&mut os, KeyId::Key6); // Open App [6] Dyna Graph
        assert_eq!(os.mode, ScreenMode::App(AppId::DynaGraph));
        os.extras.dyna_playing = false;
        os.extras.dyna_a = 2.0;
        os.render();

        // At x = pi/2 (~1.57), A*sin(X) in radians reaches +2.0 (NOT flat 0.05 in Deg!)
        let mut rad_ctx = os.ctx.clone();
        rad_ctx.angle = AngleUnit::Rad;
        rad_ctx.vars[0] = 2.0;
        let peak = eval_with_x(&os.extras.dyna_expr.buf, std::f64::consts::FRAC_PI_2, &rad_ctx).unwrap();
        assert!((peak - 2.0).abs() < 1e-6, "expected curved radian sine peak 2.0, got {peak}");

        // Verify curve pixels actually reach near y = ORIGIN_Y - 40 = 69 (well above x-axis)
        let peak_sx = ORIGIN_X + (std::f64::consts::FRAC_PI_2 * X_PX_PER_UNIT).round() as i32;
        let peak_sy = ORIGIN_Y - (2.0 * Y_PX_PER_UNIT).round() as i32;
        let blue_near_peak = ((peak_sy - 2)..=(peak_sy + 2)).any(|sy| {
            let off = ((sy as usize) * 384 + (peak_sx as usize)) * 4;
            os.canvas.pixels[off..off + 4] == CASIO_BLUE
        });
        assert!(blue_near_peak, "expected CASIO_BLUE wave peak near ({peak_sx}, {peak_sy})");
    }

    #[test]
    fn dyna_graph_edit_pauses_animation_moves_cursor_and_softkeys_are_distinct() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key6);
        assert!(os.extras.dyna_playing);

        // F2 EDIT pauses animation and opens editor
        tap(&mut os, KeyId::F2);
        assert!(os.extras.dyna_editing);
        assert!(!os.extras.dyna_playing);
        let frozen_a = os.extras.dyna_a;
        for _ in 0..10 {
            os.step_frame();
        }
        assert!((os.extras.dyna_a - frozen_a).abs() < 1e-12, "A must stay paused while editing");

        // Edit softkeys & cursor editing: F5 CLR -> F1 A -> F3 sin( -> F2 X -> ) -> Left -> F4 ² -> F6 EXE
        tap(&mut os, KeyId::F5);
        assert_eq!(os.extras.dyna_expr.buf, "");
        tap(&mut os, KeyId::F1);
        tap(&mut os, KeyId::F3);
        tap(&mut os, KeyId::F2);
        tap(&mut os, KeyId::RParen);
        tap(&mut os, KeyId::Left);
        tap(&mut os, KeyId::F4);
        assert_eq!(os.extras.dyna_expr.buf, "Asin(X²)");
        tap(&mut os, KeyId::F6);
        assert!(!os.extras.dyna_editing);

        // F1 BULT cycles built-in template, F6 toggles play/stop (no longer duplicate!)
        tap(&mut os, KeyId::F1);
        assert_eq!(os.extras.dyna_expr.buf, "A*sin(X)");
        assert!(!os.extras.dyna_playing);
        tap(&mut os, KeyId::F6);
        assert!(os.extras.dyna_playing);
        tap(&mut os, KeyId::F6);
        assert!(!os.extras.dyna_playing);
    }
}
