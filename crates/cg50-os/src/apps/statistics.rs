use sh7305_core::KeyId;
use crate::display::*;
use crate::math::{compute_linear_reg, compute_one_var, compute_quad_reg, format_f64};
use crate::os::extra_states::StatsView;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub fn handle_stats_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.stats.view != StatsView::Sheet {
        if matches!(key, KeyId::Exit | KeyId::Exe) { os.stats.view = StatsView::Sheet; }
        return;
    }
    if os.stats.editing {
        match key {
            KeyId::Exit => os.stats.editing = false, KeyId::Del => os.stats.edit.backspace(), KeyId::AcOn => os.stats.edit.clear(),
            KeyId::Exe => {
                if let Ok(v) = os.stats.edit.buf.trim().parse::<f64>() {
                    let l = &mut os.stats.lists[os.stats.col];
                    if os.stats.row < l.len() { l[os.stats.row] = v; } else { l.push(v); }
                }
                os.stats.editing = false; os.stats.row += 1;
            }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.stats.edit.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::Up => os.stats.row = os.stats.row.saturating_sub(1),
        KeyId::Down => os.stats.row = (os.stats.row + 1).min(os.stats.lists[os.stats.col].len()),
        KeyId::Left => os.stats.col = (os.stats.col + 3) % 4,
        KeyId::Right => os.stats.col = (os.stats.col + 1) % 4,
        KeyId::F1 => os.stats.view = StatsView::Plot,
        KeyId::F2 => os.stats.view = StatsView::OneVar,
        KeyId::F3 => os.stats.view = StatsView::LinReg,
        KeyId::F4 => os.stats.view = StatsView::QuadReg,
        KeyId::F5 => { let l = &mut os.stats.lists[os.stats.col]; if os.stats.row < l.len() { l.remove(os.stats.row); } }
        KeyId::F6 => { os.stats.lists[os.stats.col].clear(); os.stats.row = 0; }
        _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.stats.edit.set(tok); os.stats.editing = true; },
    }
}

pub fn render_stats(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    match os.stats.view {
        StatsView::Sheet => {
            c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
            c.fill_rect(0, BODY_Y + 20, 384, 1, SOFTKEY_BORDER);
            for col in 0..4 {
                let x = 28 + (col as i32) * 89;
                c.fill_rect(x - 1, BODY_Y, 1, BODY_H - 22, GRID_LIGHT);
                c.draw_text_centered(x + 44, BODY_Y + 6, &format!("List {}", col + 1), CASIO_BLUE_DARK, 1);
            }
            for r in 0..6 {
                let y = BODY_Y + 21 + (r as i32) * 20;
                c.fill_rect(0, y, 27, 19, ROW_ALT);
                c.draw_text_centered(13, y + 6, &format!("{}", r + 1), INK_MUTED, 1);
                c.fill_rect(0, y + 19, 384, 1, GRID_LIGHT);
                for col in 0..4 {
                    let sel = r == os.stats.row && col == os.stats.col;
                    let x = 28 + (col as i32) * 89;
                    c.fill_rect(x, y, 88, 19, if sel { CASIO_BLUE_DARK } else { WHITE });
                    let txt = if sel && os.stats.editing { format!("{}_", os.stats.edit.buf) }
                    else { os.stats.lists[col].get(r).map(|&v| format_f64(v, os.setup.display_fmt)).unwrap_or_default() };
                    c.draw_text_right(x + 84, y + 5, &txt, if sel { WHITE } else { BLACK }, 1);
                }
            }
            let cur = if os.stats.editing { format!("{}_", os.stats.edit.buf) }
            else { os.stats.lists[os.stats.col].get(os.stats.row).map(|&v| format_f64(v, os.setup.display_fmt)).unwrap_or_else(|| "0".into()) };
            c.fill_rect(0, SOFTKEY_Y - 22, 384, 22, ROW_ALT);
            c.fill_rect(0, SOFTKEY_Y - 22, 384, 1, SOFTKEY_BORDER);
            c.draw_text(8, SOFTKEY_Y - 15, &format!("List {}[{}]", os.stats.col + 1, os.stats.row + 1), INK_MUTED, 1);
            c.draw_text_right(374, SOFTKEY_Y - 15, &cur, BLACK, 1);
            draw_softkey_bar(c, &[SoftKey::action("GRPH"), SoftKey::action("1VAR"), SoftKey::action("ax+b"), SoftKey::action("ax²+"), SoftKey::action("DEL"), SoftKey::action("CLR")]);
        }
        StatsView::OneVar => {
            c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
            c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
            c.draw_text(10, BODY_Y + 6, "1-Variable", BLACK, 1);
            match compute_one_var(&os.stats.lists[0]) {
                Ok(s) => {
                    let rows = [("x̄", s.mean), ("Σx", s.sum_x), ("Σx²", s.sum_x2), ("σx", s.sigma_x), ("sx", s.s_x), ("n", s.n as f64), ("minX", s.min_x), ("Med", s.med), ("maxX", s.max_x)];
                    for (i, (k, v)) in rows.iter().enumerate() {
                        let (cx, cy) = (if i < 5 { 10 } else { 198 }, BODY_Y + 28 + ((i % 5) as i32) * 26);
                        c.fill_rect(cx, cy + 18, 176, 1, GRID_LIGHT);
                        c.draw_text(cx + 4, cy + 4, k, CASIO_BLUE_DARK, 1);
                        c.draw_text(cx + 38, cy + 4, "=", INK_MUTED, 1);
                        c.draw_text_right(cx + 172, cy + 4, &format_f64(*v, os.setup.display_fmt), BLACK, 1);
                    }
                }
                Err(e) => c.draw_text(14, BODY_Y + 36, e, CASIO_RED, 1),
            }
            draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]);
        }
        StatsView::LinReg | StatsView::QuadReg => render_reg(os, c),
        StatsView::Plot => render_stat_plot(os, c),
    }
}

fn render_reg(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    let draw_row = |c: &mut Canvas, i: i32, k: &str, v: f64, col: Rgba| {
        let y = BODY_Y + 30 + i * 24;
        c.fill_rect(12, y + 18, 360, 1, GRID_LIGHT);
        c.draw_text(16, y + 4, k, col, 1);
        c.draw_text(44, y + 4, "=", INK_MUTED, 1);
        c.draw_text_right(368, y + 4, &format_f64(v, os.setup.display_fmt), BLACK, 1);
    };
    if os.stats.view == StatsView::LinReg {
        c.draw_text(10, BODY_Y + 6, "LinearReg (ax+b)", BLACK, 1);
        c.draw_text_right(372, BODY_Y + 6, "y=ax+b", CASIO_BLUE_DARK, 1);
        match compute_linear_reg(&os.stats.lists[0], &os.stats.lists[1]) {
            Ok(r) => { draw_row(c, 0, "a", r.a, BLACK); draw_row(c, 1, "b", r.b, BLACK); draw_row(c, 2, "r", r.r, CASIO_BLUE_DARK); draw_row(c, 3, "r²", r.r2, CASIO_BLUE_DARK); }
            Err(e) => c.draw_text(14, BODY_Y + 36, e, CASIO_RED, 1),
        }
    } else {
        c.draw_text(10, BODY_Y + 6, "QuadReg (ax²+bx+c)", BLACK, 1);
        c.draw_text_right(372, BODY_Y + 6, "y=ax²+bx+c", CASIO_BLUE_DARK, 1);
        match compute_quad_reg(&os.stats.lists[0], &os.stats.lists[1]) {
            Ok(r) => { draw_row(c, 0, "a", r.a, BLACK); draw_row(c, 1, "b", r.b, BLACK); draw_row(c, 2, "c", r.c, BLACK); draw_row(c, 3, "r²", r.r2, CASIO_BLUE_DARK); }
            Err(e) => c.draw_text(14, BODY_Y + 36, e, CASIO_RED, 1),
        }
    }
    draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]);
}

fn render_stat_plot(os: &Cg50Os, c: &mut Canvas) {
    let (xs, ys) = (&os.stats.lists[0], &os.stats.lists[1]);
    let n = xs.len().min(ys.len());
    if n < 2 { c.draw_text(14, BODY_Y + 40, "Need >=2 points in List1 & List2", CASIO_RED, 1); draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]); return; }
    let (mut xmin, mut xmax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut ymin, mut ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    for i in 0..n { xmin = xmin.min(xs[i]); xmax = xmax.max(xs[i]); ymin = ymin.min(ys[i]); ymax = ymax.max(ys[i]); }
    let (dx, dy) = ((xmax - xmin).max(1.0) * 0.15, (ymax - ymin).max(1.0) * 0.15);
    xmin -= dx; xmax += dx; ymin -= dy; ymax += dy;
    let map_x = |x: f64| 20 + (((x - xmin) / (xmax - xmin)) * 344.0) as i32;
    let map_y = |y: f64| SOFTKEY_Y - 14 - (((y - ymin) / (ymax - ymin)) * 140.0) as i32;
    let clip = ClipRect { x0: 10, y0: BODY_Y + 4, x1: 374, y1: SOFTKEY_Y - 4 };
    c.stroke_rect(10, BODY_Y + 4, 364, BODY_H - 8, CARD_BORDER);
    if let Ok(r) = compute_linear_reg(xs, ys) {
        c.draw_line_clipped(map_x(xmin), map_y(r.a * xmin + r.b), map_x(xmax), map_y(r.a * xmax + r.b), CASIO_RED, clip);
    }
    for i in 0..n { c.fill_circle(map_x(xs[i]), map_y(ys[i]), 3, CASIO_BLUE); }
    draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]);
}
