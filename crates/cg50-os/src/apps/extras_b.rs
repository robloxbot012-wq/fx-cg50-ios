use sh7305_core::KeyId;
use crate::display::*;
use crate::math::{eval_expr, eval_with_x, format_f64};
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub fn handle_dyna_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.dyna_editing {
        match key {
            KeyId::Exit | KeyId::Exe => os.extras.dyna_editing = false,
            KeyId::Del => os.extras.dyna_expr.backspace(), KeyId::AcOn => os.extras.dyna_expr.clear(),
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.extras.dyna_expr.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::F1 => os.extras.dyna_playing = !os.extras.dyna_playing,
        KeyId::F2 => os.extras.dyna_editing = true,
        KeyId::Left => { os.extras.dyna_playing = false; os.extras.dyna_a -= 0.25; }
        KeyId::Right => { os.extras.dyna_playing = false; os.extras.dyna_a += 0.25; }
        _ => {}
    }
}

pub fn render_dyna(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    let (ox, oy) = (192, BODY_Y + 84);
    c.fill_rect(0, oy, 384, 1, AXIS_GRAY); c.fill_rect(ox, BODY_Y, 1, BODY_H, AXIS_GRAY);
    let mut ctx = os.ctx.clone();
    ctx.vars[0] = os.extras.dyna_a;
    let clip = ClipRect { x0: 0, y0: BODY_Y, x1: 384, y1: SOFTKEY_Y };
    let mut prev: Option<(i32, i32)> = None;
    for sx in 0..384 {
        let x = -6.3 + (sx as f64 / 384.0) * 12.6;
        if let Ok(y) = eval_with_x(&os.extras.dyna_expr.buf, x, &ctx) {
            if y.is_finite() {
                let sy = oy - (y * 24.0) as i32;
                if let Some((lx, ly)) = prev { if (sy - ly).abs() < 160 { c.draw_line_clipped(lx, ly, sx, sy, CASIO_BLUE, clip); } }
                prev = Some((sx, sy));
            } else { prev = None; }
        }
    }
    let expr = if os.extras.dyna_editing { format!("{}_", os.extras.dyna_expr.buf) } else { os.extras.dyna_expr.buf.clone() };
    c.draw_text(8, BODY_Y + 6, &format!("Y={}  A={:.2}", expr, os.extras.dyna_a), CASIO_BLUE_DARK, 1);
    draw_softkey_bar(c, &[SoftKey::action(if os.extras.dyna_playing { "STOP" } else { "PLAY" }), SoftKey::action("EDIT"), None, None, None, None]);
}

pub fn handle_rec_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.rec_editing {
        match key {
            KeyId::Exit | KeyId::Exe => os.extras.rec_editing = false, KeyId::Del => os.extras.rec_expr.backspace(),
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.extras.rec_expr.insert_str(tok); },
        }
        return;
    }
    match key { KeyId::F1 => os.extras.rec_editing = true, KeyId::F6 => os.extras.rec_show_table = !os.extras.rec_show_table, _ => {} }
}

pub fn render_rec(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    let expr = if os.extras.rec_editing { format!("{}_", os.extras.rec_expr.buf) } else { os.extras.rec_expr.buf.clone() };
    c.draw_text(10, BODY_Y + 6, &format!("an+1={}  (a0={})", expr, os.extras.rec_a0), BLACK, 1);
    let mut ctx = os.ctx.clone();
    let mut a = os.extras.rec_a0;
    for n in 0..7 {
        let y = BODY_Y + 22 + (n as i32) * 20;
        if n % 2 == 1 { c.fill_rect(4, y, 376, 19, ROW_ALT); }
        c.fill_rect(4, y + 19, 376, 1, GRID_LIGHT);
        c.draw_text(14, y + 5, &format!("n={}", n), INK_MUTED, 1);
        c.draw_text_right(368, y + 5, &format_f64(a, os.setup.display_fmt), BLACK, 1);
        ctx.vars[0] = a;
        if let Ok(v) = eval_expr(&os.extras.rec_expr.buf, &mut ctx) {
            if let Ok(nv) = crate::math::ops::val_as_real(&v) { a = nv; }
        }
    }
    draw_softkey_bar(c, &[SoftKey::action("EDIT"), None, None, None, None, SoftKey::action("TABL")]);
}
