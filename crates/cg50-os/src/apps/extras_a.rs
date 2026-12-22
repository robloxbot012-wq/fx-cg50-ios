use sh7305_core::KeyId;
use crate::display::*;
use crate::math::{eval_readonly, format_f64, ops::val_as_real};
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

fn eval_cell(os: &Cg50Os, r: usize, c: usize, depth: u8) -> Option<f64> {
    if depth > 4 { return None; }
    let raw = os.extras.sheet_cells[r][c].trim();
    if raw.is_empty() { return None; }
    if let Some(f) = raw.strip_prefix('=') {
        let up = f.to_ascii_uppercase();
        if let Some(inner) = up.strip_prefix("SUM(").and_then(|s| s.strip_suffix(')')) {
            if let Some((a, b)) = inner.split_once(':') {
                let (c0, r0) = parse_ref(a)?; let (c1, r1) = parse_ref(b)?;
                let mut sum = 0.0;
                for rr in r0.min(r1)..=r0.max(r1) { for cc in c0.min(c1)..=c0.max(c1) { sum += eval_cell(os, rr, cc, depth + 1).unwrap_or(0.0); } }
                return Some(sum);
            }
        }
        let mut expanded = up;
        for rr in (0..8).rev() {
            for cc in 0..4 {
                let tag = format!("{}{}", (b'A' + cc as u8) as char, rr + 1);
                if expanded.contains(&tag) {
                    let v = eval_cell(os, rr, cc, depth + 1).unwrap_or(0.0);
                    expanded = expanded.replace(&tag, &format!("({})", v));
                }
            }
        }
        return eval_readonly(&expanded, &os.ctx).ok().and_then(|v| val_as_real(&v).ok());
    }
    eval_readonly(raw, &os.ctx).ok().and_then(|v| val_as_real(&v).ok())
}

fn parse_ref(s: &str) -> Option<(usize, usize)> {
    let b = s.trim().as_bytes();
    if b.len() < 2 { return None; }
    let c = b[0].checked_sub(b'A')? as usize;
    let r = std::str::from_utf8(&b[1..]).ok()?.parse::<usize>().ok()?.checked_sub(1)?;
    if c < 4 && r < 8 { Some((c, r)) } else { None }
}

pub fn handle_sheet_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.sheet_editing {
        match key {
            KeyId::Exit => os.extras.sheet_editing = false, KeyId::Del => os.extras.sheet_edit.backspace(), KeyId::AcOn => os.extras.sheet_edit.clear(),
            KeyId::Exe => { os.extras.sheet_cells[os.extras.sheet_r][os.extras.sheet_c] = os.extras.sheet_edit.buf.trim().into(); os.extras.sheet_editing = false; os.extras.sheet_r = (os.extras.sheet_r + 1) % 8; }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.extras.sheet_edit.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::Up => os.extras.sheet_r = (os.extras.sheet_r + 7) % 8, KeyId::Down => os.extras.sheet_r = (os.extras.sheet_r + 1) % 8,
        KeyId::Left => os.extras.sheet_c = (os.extras.sheet_c + 3) % 4, KeyId::Right => os.extras.sheet_c = (os.extras.sheet_c + 1) % 4,
        KeyId::F1 | KeyId::Exe => { os.extras.sheet_edit.set(&os.extras.sheet_cells[os.extras.sheet_r][os.extras.sheet_c]); os.extras.sheet_editing = true; }
        KeyId::F2 => os.extras.sheet_cells[os.extras.sheet_r][os.extras.sheet_c].clear(),
        _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.extras.sheet_edit.set(tok); os.extras.sheet_editing = true; },
    }
}

pub fn render_sheet(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    c.fill_rect(0, BODY_Y, 384, 19, ROW_ALT);
    c.fill_rect(0, BODY_Y + 19, 384, 1, SOFTKEY_BORDER);
    for col in 0..4 {
        let x = 28 + (col as i32) * 89;
        c.fill_rect(x - 1, BODY_Y, 1, BODY_H - 22, GRID_LIGHT);
        c.draw_text_centered(x + 44, BODY_Y + 6, &format!("{}", (b'A' + col as u8) as char), CASIO_BLUE_DARK, 1);
    }
    for r in 0..6 {
        let y = BODY_Y + 20 + (r as i32) * 20;
        c.fill_rect(0, y, 27, 19, ROW_ALT);
        c.draw_text_centered(13, y + 6, &format!("{}", r + 1), INK_MUTED, 1);
        c.fill_rect(0, y + 19, 384, 1, GRID_LIGHT);
        for col in 0..4 {
            let (x, sel) = (28 + (col as i32) * 89, r == os.extras.sheet_r && col == os.extras.sheet_c);
            c.fill_rect(x, y, 88, 19, if sel { CASIO_BLUE_DARK } else { WHITE });
            let txt = eval_cell(os, r, col, 0).map(|v| format_f64(v, os.setup.display_fmt)).unwrap_or_else(|| os.extras.sheet_cells[r][col].clone());
            c.draw_text_right(x + 84, y + 5, &txt, if sel { WHITE } else { BLACK }, 1);
        }
    }
    let bar = if os.extras.sheet_editing { format!("{}_", os.extras.sheet_edit.buf) } else { os.extras.sheet_cells[os.extras.sheet_r][os.extras.sheet_c].clone() };
    c.fill_rect(0, SOFTKEY_Y - 22, 384, 22, ROW_ALT);
    c.fill_rect(0, SOFTKEY_Y - 22, 384, 1, SOFTKEY_BORDER);
    c.draw_text(8, SOFTKEY_Y - 15, &format!("{}{}: {}", (b'A' + os.extras.sheet_c as u8) as char, os.extras.sheet_r + 1, bar), BLACK, 1);
    draw_softkey_bar(c, &[SoftKey::action("EDIT"), SoftKey::action("DEL"), None, None, None, None]);
}
