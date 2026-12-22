use sh7305_core::KeyId;
use crate::display::*;
use crate::math::{eval_expr, format_f64, ops::val_as_real};
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub fn handle_rec_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.rec_editing {
        match key {
            KeyId::Exit | KeyId::Exe | KeyId::F6 => os.extras.rec_editing = false,
            KeyId::Del => os.extras.rec_expr.backspace(),
            KeyId::AcOn | KeyId::F5 => os.extras.rec_expr.clear(),
            KeyId::Left => os.extras.rec_expr.move_left(),
            KeyId::Right => os.extras.rec_expr.move_right(),
            KeyId::F1 => os.extras.rec_expr.insert_str("A"),
            KeyId::F2 => os.extras.rec_expr.insert_str("N"),
            KeyId::F3 => os.extras.rec_expr.insert_str("×"),
            KeyId::F4 => os.extras.rec_expr.insert_str("²"),
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.extras.rec_expr.insert_str(tok);
                }
            }
        }
        return;
    }

    match key {
        KeyId::F1 => os.extras.rec_editing = true,
        KeyId::F2 => os.extras.rec_a0 -= 1.0,
        KeyId::F3 => os.extras.rec_a0 += 1.0,
        KeyId::F4 => {
            os.extras.rec_expr.set("2*A");
            os.extras.rec_a0 = 1.0;
        }
        KeyId::F5 => {
            os.extras.rec_expr.set("A+2");
            os.extras.rec_a0 = 1.0;
        }
        KeyId::F6 => os.extras.rec_show_table = !os.extras.rec_show_table,
        _ => {}
    }
}

fn fit_text(s: &str, max_px: i32) -> String {
    let max_chars = (max_px / 7).max(1) as usize;
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else if max_chars <= 1 {
        "▸".into()
    } else {
        let mut out: String = chars[..max_chars - 1].iter().collect();
        out.push('▸');
        out
    }
}

pub fn render_rec(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);

    // Authentic Casio Recursion formula header strip
    c.fill_vgradient(0, BODY_Y, 384, 20, [238, 245, 254, 255], [224, 235, 250, 255]);
    c.fill_rect(0, BODY_Y + 20, 384, 1, STATUS_BORDER);

    let a0_text = format!("a0={}", format_f64(os.extras.rec_a0, os.setup.display_fmt));
    let a0_w = Canvas::measure_text(&a0_text, 1) + 8;
    let a0_x = 378 - a0_w;
    c.fill_rect(a0_x, BODY_Y + 3, a0_w, 14, WHITE);
    c.stroke_rect(a0_x, BODY_Y + 3, a0_w, 14, CASIO_BLUE);
    c.draw_text(a0_x + 4, BODY_Y + 6, &a0_text, CASIO_BLUE_DARK, 1);

    c.draw_text(8, BODY_Y + 6, "a(n+1)=", CASIO_BLUE_DARK, 1);
    let expr_x = 60;
    let box_w = (a0_x - expr_x - 3).max(40);
    if os.extras.rec_editing {
        c.fill_rect(expr_x - 2, BODY_Y + 3, box_w, 14, WHITE);
        c.stroke_rect(expr_x - 2, BODY_Y + 3, box_w, 14, CASIO_BLUE);
    }
    let visible_expr = fit_text(&os.extras.rec_expr.buf, box_w - 6);
    c.draw_text(expr_x, BODY_Y + 6, &visible_expr, BLACK, 1);
    if os.extras.rec_editing {
        let prefix: String = os
            .extras
            .rec_expr
            .buf
            .chars()
            .take(os.extras.rec_expr.cursor)
            .collect();
        let cur_x = (expr_x + Canvas::measure_text(&prefix, 1)).min(expr_x + box_w - 5);
        c.fill_rect(cur_x, BODY_Y + 5, 2, 10, CASIO_BLUE);
    }

    // Compute 7 sequence terms and running cumulative partial sums
    let mut ctx = os.ctx.clone();
    let mut a = os.extras.rec_a0;
    let mut terms = Vec::with_capacity(7);
    let mut cum_sums = Vec::with_capacity(7);
    let mut running = 0.0;
    for i in 0..7 {
        terms.push(a);
        running += a;
        cum_sums.push(running);
        ctx.vars[0] = a;
        ctx.vars[13] = i as f64;
        if let Ok(v) = eval_expr(&os.extras.rec_expr.buf, &mut ctx) {
            if let Ok(nv) = val_as_real(&v) {
                if nv.is_finite() {
                    a = nv;
                }
            }
        }
    }

    if os.extras.rec_show_table {
        render_rec_table(os, c, &terms, &cum_sums);
    } else {
        render_rec_plot(os, c, &terms);
    }

    if os.extras.rec_editing {
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("an"),
                SoftKey::action("n"),
                SoftKey::action("×"),
                SoftKey::action("x²"),
                SoftKey::action("CLR"),
                SoftKey::selected("DONE"),
            ],
        );
    } else {
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("EDIT"),
                SoftKey::action("a0-"),
                SoftKey::action("a0+"),
                SoftKey::action("GEO"),
                SoftKey::action("LIN"),
                SoftKey::selected(if os.extras.rec_show_table { "PLOT" } else { "TABL" }),
            ],
        );
    }
}

fn render_rec_table(os: &Cg50Os, c: &mut Canvas, terms: &[f64], cum_sums: &[f64]) {
    let (x0, y0, tw, rh) = (6, BODY_Y + 25, 372, 17);
    let col1 = x0 + 54;
    let col2 = x0 + 212;
    let th = rh * (1 + terms.len() as i32) + 1;

    // Header row
    c.fill_vgradient(x0 + 1, y0 + 1, tw - 2, rh - 1, CASIO_BLUE_SHEEN, CASIO_BLUE_DARK);
    c.draw_text_centered(x0 + 27, y0 + 5, "n", WHITE, 1);
    c.draw_text_centered((col1 + col2) / 2, y0 + 5, "an", WHITE, 1);
    c.draw_text_centered((col2 + x0 + tw) / 2, y0 + 5, "Σan", WHITE, 1);
    c.fill_rect(x0 + 1, y0 + rh, tw - 2, 1, CASIO_BLUE_DARK);

    // Data rows (n = 0..6)
    let an_w = col2 - col1 - 12;
    let sum_w = (x0 + tw) - col2 - 12;
    for (i, (&t, &s)) in terms.iter().zip(cum_sums.iter()).enumerate() {
        let y = y0 + rh + (i as i32) * rh;
        let bg = if i % 2 == 1 { ROW_ALT } else { WHITE };
        c.fill_rect(x0 + 1, y + 1, tw - 2, rh - 1, bg);
        c.draw_text_centered(x0 + 27, y + 5, &format!("{}", i), INK_MUTED, 1);
        let t_str = fit_text(&format_f64(t, os.setup.display_fmt), an_w);
        let s_str = fit_text(&format_f64(s, os.setup.display_fmt), sum_w);
        c.draw_text_right(col2 - 6, y + 5, &t_str, BLACK, 1);
        c.draw_text_right(x0 + tw - 6, y + 5, &s_str, CASIO_BLUE_DARK, 1);
        if i + 1 < terms.len() {
            c.fill_rect(x0 + 1, y + rh, tw - 2, 1, GRID_LIGHT);
        }
    }

    // Column dividers and outer crisp frame LAST (zero missing 1px edges)
    c.fill_rect(col1, y0 + 1, 1, th - 2, CARD_BORDER);
    c.fill_rect(col2, y0 + 1, 1, th - 2, CARD_BORDER);
    c.stroke_rect(x0, y0, tw, th, SOFTKEY_BORDER);
}

fn render_rec_plot(os: &Cg50Os, c: &mut Canvas, terms: &[f64]) {
    let (px, py, pw, ph) = (16, BODY_Y + 26, 352, 134);
    let clip = ClipRect { x0: px, y0: py, x1: px + pw, y1: py + ph };

    // Subtle plot background and grid dots
    c.fill_rect(px, py, pw, ph, WHITE);
    if os.setup.grid {
        for gx in (px + 24..px + pw).step_by(24) {
            for gy in (py + 22..py + ph).step_by(22) {
                c.set_pixel(gx, gy, GRID_LIGHT);
            }
        }
    }

    let mut min_v = 0.0f64;
    let mut max_v = 0.0f64;
    for &t in terms {
        if t.is_finite() {
            min_v = min_v.min(t);
            max_v = max_v.max(t);
        }
    }
    let span = (max_v - min_v).max(1.0);
    let pad = span * 0.12;
    let y_lo = min_v - pad;
    let y_hi = max_v + pad;
    let map_y = |v: f64| -> i32 {
        let norm = (v - y_lo) / (y_hi - y_lo);
        (py + ph - 6) - (norm * (ph - 12) as f64).round() as i32
    };

    // Axes
    let axis_y = map_y(0.0).clamp(py + 4, py + ph - 4);
    if os.setup.axes {
        c.fill_rect(px, axis_y, pw, 1, AXIS_GRAY);
        c.fill_rect(px + 12, py, 1, ph, AXIS_GRAY);
    }

    // Plot sequence stems, connecting segments, and Casio square markers
    let count = terms.len().max(2);
    let x_start = px + 18;
    let x_span = pw - 36;
    let mut prev: Option<(i32, i32)> = None;
    for (i, &t) in terms.iter().enumerate() {
        let sx = x_start + ((i as i32) * x_span) / ((count - 1) as i32);
        let sy = map_y(t).clamp(py + 4, py + ph - 4);
        // Discrete vertical stem
        let (st_y0, st_y1) = if sy < axis_y { (sy, axis_y) } else { (axis_y, sy) };
        c.fill_rect(sx, st_y0, 1, (st_y1 - st_y0).max(1), GRID_LIGHT);
        if let Some((lx, ly)) = prev {
            c.draw_line_clipped(lx, ly, sx, sy, CASIO_BLUE, clip);
        }
        prev = Some((sx, sy));
        c.fill_rect(sx - 2, sy - 2, 5, 5, CASIO_RED);
        c.set_pixel(sx, sy, WHITE);
    }

    c.stroke_rect(px, py, pw, ph, CARD_BORDER);
    c.draw_text(
        px + 18,
        py + 4,
        &format!("max={}", format_f64(max_v, os.setup.display_fmt)),
        INK_MUTED,
        1,
    );
}

#[cfg(test)]
mod tests {
    use sh7305_core::{HostWallClock, KeyId};
    use crate::os::Cg50Os;
    use crate::display::{BODY_Y, SOFTKEY_BORDER, SOFTKEY_Y, WHITE};

    fn tap(os: &mut Cg50Os, k: KeyId) {
        os.set_key(k, true);
        os.set_key(k, false);
        os.step_frame();
    }

    #[test]
    fn recursion_edit_softkeys_cursor_and_table_bottom_margin() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key8); // Open Recursion [8]

        // Table bottom border is at y0 + th - 1 = (24 + 25) + (17 * 8 + 1) - 1 = 185, leaving >= 2px white margin above SOFTKEY_Y (192)
        let fb = os.framebuffer_rgba();
        let px = |x: usize, y: usize| -> [u8; 4] {
            let off = (y * 384 + x) * 4;
            [fb[off], fb[off + 1], fb[off + 2], fb[off + 3]]
        };
        let bot_y = (BODY_Y + 25 + 17 * 8) as usize;
        assert!(bot_y + 2 < SOFTKEY_Y as usize);
        assert_eq!(px(20, bot_y), SOFTKEY_BORDER);
        assert_eq!(px(20, bot_y + 1), WHITE);
        assert_eq!(px(20, bot_y + 2), WHITE);

        // Enter edit mode via F1, use F5 CLR + F1 (an) + ADD + F2 (n) + F6 DONE
        tap(&mut os, KeyId::F1);
        assert!(os.extras.rec_editing);
        tap(&mut os, KeyId::F5);
        assert_eq!(os.extras.rec_expr.buf, "");
        tap(&mut os, KeyId::F1);
        tap(&mut os, KeyId::Add);
        tap(&mut os, KeyId::F2);
        assert_eq!(os.extras.rec_expr.buf, "A+N");
        tap(&mut os, KeyId::Left);
        assert_eq!(os.extras.rec_expr.cursor, 2);
        tap(&mut os, KeyId::F6);
        assert!(!os.extras.rec_editing);

        // Toggle to Plot and back to Table
        tap(&mut os, KeyId::F6);
        assert!(!os.extras.rec_show_table);
        tap(&mut os, KeyId::F6);
        assert!(os.extras.rec_show_table);
    }
}
