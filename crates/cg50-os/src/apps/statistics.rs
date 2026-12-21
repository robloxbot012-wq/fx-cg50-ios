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
            c.fill_rect(0, BODY_Y, 384, 20, CASIO_BLUE_LIGHT);
            for col in 0..4 { c.draw_text(34 + (col as i32) * 88, BODY_Y + 6, &format!("List{}", col + 1), CASIO_BLUE_DARK, 1); }
            for r in 0..7 {
                let y = BODY_Y + 22 + (r as i32) * 20;
                c.draw_text(6, y + 5, &format!("{}", r + 1), INK_MUTED, 1);
                for col in 0..4 {
                    let sel = r == os.stats.row && col == os.stats.col;
                    let x = 28 + (col as i32) * 88;
                    c.fill_rect(x, y, 84, 18, if sel { CASIO_BLUE } else if r % 2 == 1 { ROW_ALT } else { WHITE });
                    let txt = if sel && os.stats.editing { format!("{}_", os.stats.edit.buf) }
                    else { os.stats.lists[col].get(r).map(|&v| format_f64(v, os.setup.display_fmt)).unwrap_or_default() };
                    c.draw_text_right(x + 80, y + 4, &txt, if sel { WHITE } else { BLACK }, 1);
                }
            }
            draw_softkey_bar(c, &[SoftKey::action("GRPH"), SoftKey::action("1VAR"), SoftKey::action("ax+b"), SoftKey::action("ax²+"), SoftKey::action("DEL"), SoftKey::action("CLR")]);
        }
        StatsView::OneVar => {
            c.draw_text(10, BODY_Y + 6, "1-Variable (List 1)", CASIO_BLUE_DARK, 1);
            match compute_one_var(&os.stats.lists[0]) {
                Ok(s) => {
                    let rows = [("x̄", s.mean), ("Σx", s.sum_x), ("Σx²", s.sum_x2), ("σx", s.sigma_x), ("sx", s.s_x), ("n", s.n as f64), ("minX", s.min_x), ("Med", s.med), ("maxX", s.max_x)];
                    for (i, (k, v)) in rows.iter().enumerate() {
                        let (cx, cy) = (if i < 5 { 12 } else { 200 }, BODY_Y + 26 + ((i % 5) as i32) * 26);
                        c.draw_text(cx, cy, &format!("{} = {}", k, format_f64(*v, os.setup.display_fmt)), BLACK, 1);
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
    if os.stats.view == StatsView::LinReg {
        c.draw_text(10, BODY_Y + 8, "LinearReg (y = ax + b)", CASIO_BLUE_DARK, 1);
        match compute_linear_reg(&os.stats.lists[0], &os.stats.lists[1]) {
            Ok(r) => {
                c.draw_text(14, BODY_Y + 34, &format!("a  = {}", format_f64(r.a, os.setup.display_fmt)), BLACK, 1);
                c.draw_text(14, BODY_Y + 56, &format!("b  = {}", format_f64(r.b, os.setup.display_fmt)), BLACK, 1);
                c.draw_text(14, BODY_Y + 78, &format!("r  = {}", format_f64(r.r, os.setup.display_fmt)), CASIO_BLUE_DARK, 1);
                c.draw_text(14, BODY_Y + 100, &format!("r² = {}", format_f64(r.r2, os.setup.display_fmt)), CASIO_BLUE_DARK, 1);
            }
            Err(e) => c.draw_text(14, BODY_Y + 36, e, CASIO_RED, 1),
        }
    } else {
        c.draw_text(10, BODY_Y + 8, "QuadReg (y = ax² + bx + c)", CASIO_BLUE_DARK, 1);
        match compute_quad_reg(&os.stats.lists[0], &os.stats.lists[1]) {
            Ok(r) => {
                c.draw_text(14, BODY_Y + 34, &format!("a  = {}", format_f64(r.a, os.setup.display_fmt)), BLACK, 1);
                c.draw_text(14, BODY_Y + 56, &format!("b  = {}", format_f64(r.b, os.setup.display_fmt)), BLACK, 1);
                c.draw_text(14, BODY_Y + 78, &format!("c  = {}", format_f64(r.c, os.setup.display_fmt)), BLACK, 1);
                c.draw_text(14, BODY_Y + 100, &format!("r² = {}", format_f64(r.r2, os.setup.display_fmt)), CASIO_BLUE_DARK, 1);
            }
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
