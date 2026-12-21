use sh7305_core::KeyId;
use crate::display::*;
use crate::math::format_f64;
use crate::os::extra_states::ConicView;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

const CONIC_NAMES: [&str; 4] = ["Y=A(X-H)²+K (Parabola)", "(X-H)²+(Y-K)²=R² (Circle)", "(X-H)²/A²+(Y-K)²/B²=1", "(X-H)²/A²-(Y-K)²/B²=1"];

pub fn handle_conic_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    match os.conic.view {
        ConicView::Select => match key {
            KeyId::Up => os.conic.kind = (os.conic.kind + 3) % 4, KeyId::Down => os.conic.kind = (os.conic.kind + 1) % 4,
            KeyId::Exe | KeyId::F6 => { os.conic.view = ConicView::Edit; os.conic.row = 0; os.conic.editing = false; } _ => {}
        },
        ConicView::Edit => {
            if os.conic.editing {
                match key {
                    KeyId::Exit => os.conic.editing = false, KeyId::Del => os.conic.edit.backspace(),
                    KeyId::Exe => { if let Ok(v) = os.conic.edit.buf.trim().parse::<f64>() { os.conic.params[os.conic.row] = v; } os.conic.editing = false; os.conic.row = (os.conic.row + 1) % 4; }
                    _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.conic.edit.insert_str(tok); },
                }
                return;
            }
            match key {
                KeyId::Exit => os.conic.view = ConicView::Select,
                KeyId::Up => os.conic.row = (os.conic.row + 3) % 4, KeyId::Down => os.conic.row = (os.conic.row + 1) % 4,
                KeyId::F6 | KeyId::Exe => os.conic.view = ConicView::Plot,
                _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.conic.edit.set(tok); os.conic.editing = true; },
            }
        }
        ConicView::Plot => if matches!(key, KeyId::Exit | KeyId::F6) { os.conic.view = ConicView::Edit; },
    }
}

pub fn render_conic(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    match os.conic.view {
        ConicView::Select => {
            c.draw_text(10, BODY_Y + 6, "Conic Graphs", CASIO_BLUE_DARK, 1);
            for (i, n) in CONIC_NAMES.iter().enumerate() {
                let (y, sel) = (BODY_Y + 28 + (i as i32) * 32, i == os.conic.kind);
                c.fill_rect(8, y, 368, 26, if sel { CASIO_BLUE } else { ROW_ALT });
                c.draw_text(16, y + 8, n, if sel { WHITE } else { BLACK }, 1);
            }
            draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::selected("OPEN")]);
        }
        ConicView::Edit => {
            c.draw_text(10, BODY_Y + 6, CONIC_NAMES[os.conic.kind], CASIO_BLUE_DARK, 1);
            let lbls = match os.conic.kind { 0 => ["A", "-", "H", "K"], 1 => ["R", "-", "H", "K"], _ => ["A", "B", "H", "K"] };
            for i in 0..4 {
                let (y, sel) = (BODY_Y + 28 + (i as i32) * 28, i == os.conic.row);
                c.fill_rect(8, y, 368, 24, if sel { CASIO_BLUE } else { ROW_ALT });
                c.draw_text(16, y + 7, lbls[i], if sel { WHITE } else { BLACK }, 1);
                let txt = if sel && os.conic.editing { format!("{}_", os.conic.edit.buf) } else { format_f64(os.conic.params[i], os.setup.display_fmt) };
                c.draw_text_right(366, y + 7, &txt, if sel { SHIFT_YELLOW } else { CASIO_BLUE_DARK }, 1);
            }
            draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::selected("DRAW")]);
        }
        ConicView::Plot => {
            let (a, b, h, k) = (os.conic.params[0].max(0.05), os.conic.params[1].max(0.05), os.conic.params[2], os.conic.params[3]);
            let (ox, oy, sc) = (192, BODY_Y + 84, 16.0f64);
            c.fill_rect(0, oy, 384, 1, AXIS_GRAY); c.fill_rect(ox, BODY_Y, 1, BODY_H, AXIS_GRAY);
            for i in 0..360 {
                let t = (i as f64 / 360.0) * std::f64::consts::TAU;
                let (x, y) = match os.conic.kind {
                    0 => { let xv = -8.0 + (i as f64) * (16.0 / 360.0); (xv, a * (xv - h).powi(2) + k) }
                    1 => (h + a * t.cos(), k + a * t.sin()), 2 => (h + a * t.cos(), k + b * t.sin()),
                    _ => { let u = -2.2 + (i as f64) * (4.4 / 360.0); (h + a * u.cosh() * if i % 2 == 0 { 1.0 } else { -1.0 }, k + b * u.sinh()) }
                };
                let (px, py) = (ox + (x * sc) as i32, oy - (y * sc) as i32);
                if px >= 0 && px < 384 && py >= BODY_Y && py < SOFTKEY_Y { c.fill_rect(px, py, 2, 2, CASIO_ORANGE); }
            }
            c.draw_text(8, BODY_Y + 6, &format!("Vtx/Ctr ({},{})", format_f64(h, os.setup.display_fmt), format_f64(k, os.setup.display_fmt)), CASIO_BLUE_DARK, 1);
            draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EDIT")]);
        }
    }
}
