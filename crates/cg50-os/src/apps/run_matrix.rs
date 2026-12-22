use sh7305_core::KeyId;
use crate::display::*;
use crate::math::{eval_expr, exact_real_math, exact_root_from_f64, format_f64, format_rational_math, format_value, Value};
use crate::os::frac_edit;
use crate::os::key_input::key_to_token;
use crate::os::state::{HistoryEntry, RunBank};
use crate::os::Cg50Os;

pub fn handle_run_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.run.bank == RunBank::MatEdit {
        handle_mat_edit(os, key, shift, alpha);
        return;
    }
    match key {
        KeyId::Optn => { os.run.bank = RunBank::Optn1; return; }
        KeyId::Vars => { os.run.bank = RunBank::Vars; return; }
        KeyId::Exit => { os.run.bank = RunBank::Home; return; }
        KeyId::AcOn => { os.run.input.clear(); os.run.hist_cursor = None; return; }
        KeyId::Del => { frac_edit::backspace_math(&mut os.run.input); return; }
        KeyId::Left => { os.run.input.move_left(); return; }
        KeyId::Right => { os.run.input.move_right(); return; }
        KeyId::Frac if !alpha && os.setup.math_io => { frac_edit::insert_fraction(&mut os.run.input, shift); return; }
        KeyId::Up => {
            if frac_edit::move_up(&mut os.run.input) { return; }
            if !os.run.history.is_empty() {
                let idx = os.run.hist_cursor.map(|i| i.saturating_sub(1)).unwrap_or(os.run.history.len() - 1);
                os.run.hist_cursor = Some(idx);
                os.run.input.set(&os.run.history[idx].expr);
            }
            return;
        }
        KeyId::Down => {
            if frac_edit::move_down(&mut os.run.input) { return; }
            if let Some(i) = os.run.hist_cursor {
                if i + 1 < os.run.history.len() {
                    os.run.hist_cursor = Some(i + 1);
                    os.run.input.set(&os.run.history[i + 1].expr);
                } else { os.run.hist_cursor = None; os.run.input.clear(); }
            }
            return;
        }
        KeyId::Sd if !alpha => {
            if let Some(last) = os.run.history.last_mut() {
                if shift {
                    let cur = last.mixed_override.unwrap_or(os.setup.mixed_frac);
                    last.mixed_override = Some(!cur);
                    last.force_decimal = false;
                } else { last.force_decimal = !last.force_decimal; }
            }
            return;
        }
        KeyId::Exe => {
            let expr = os.run.input.buf.trim().to_string();
            if !expr.is_empty() {
                let res = eval_expr(&expr, &mut os.ctx).map_err(|e| e.to_string());
                os.run.history.push(HistoryEntry { expr, result: res, force_decimal: false, mixed_override: None });
                if os.run.history.len() > 48 { os.run.history.remove(0); }
                os.run.input.clear();
                os.run.hist_cursor = None;
            }
            return;
        }
        KeyId::F1 | KeyId::F2 | KeyId::F3 | KeyId::F4 | KeyId::F5 | KeyId::F6 => {
            handle_run_fn(os, key);
            return;
        }
        _ => {}
    }
    if let Some(tok) = key_to_token(key, shift, alpha) {
        if os.run.input.buf.is_empty() && matches!(tok, "+" | "-" | "×" | "÷" | "^" | "²") && !os.run.history.is_empty() {
            os.run.input.insert_str("Ans");
        }
        os.run.input.insert_str(tok);
    }
}

fn handle_run_fn(os: &mut Cg50Os, key: KeyId) {
    let f = match key { KeyId::F1 => 0, KeyId::F2 => 1, KeyId::F3 => 2, KeyId::F4 => 3, KeyId::F5 => 4, _ => 5 };
    match os.run.bank {
        RunBank::Home => match f {
            0 => os.run.hist_cursor = if os.run.history.is_empty() { None } else { Some(0) },
            1 => os.run.bank = RunBank::Del,
            2 => os.run.bank = RunBank::MatSelect,
            3 => os.run.bank = RunBank::Math,
            4 => os.run.bank = RunBank::Optn1,
            _ => os.run.bank = RunBank::Vars,
        },
        RunBank::Del => {
            if f == 0 { os.run.input.clear(); } else if f == 1 { os.run.history.clear(); os.run.input.clear(); }
            os.run.bank = RunBank::Home;
        }
        RunBank::Math => {
            let tok = match f { 0 => "d/dx(", 1 => "∫(", 2 => "logab(", 3 => "Abs(", 4 => "Mat ", _ => "" };
            if !tok.is_empty() { os.run.input.insert_str(tok); }
            os.run.bank = RunBank::Home;
        }
        RunBank::Optn1 => match f {
            0 => os.run.input.insert_str("det(Mat A)"),
            1 => os.run.input.insert_str("trn(Mat A)"),
            2 => os.run.input.insert_str("i"),
            3 => os.run.input.insert_str("d/dx("),
            4 => os.run.input.insert_str("∫("),
            _ => os.run.bank = RunBank::Optn2,
        },
        RunBank::Optn2 => match f {
            0 => os.run.input.insert_str("sinh("),
            1 => os.run.input.insert_str("nPr("),
            2 => os.run.input.insert_str("nCr("),
            3 => os.run.input.insert_str("!"),
            4 => os.run.input.insert_str("Abs("),
            _ => os.run.bank = RunBank::Optn1,
        },
        RunBank::Vars => {
            if f < 6 { os.run.input.insert_str(&format!("Y{}(", f + 1)); }
            os.run.bank = RunBank::Home;
        }
        RunBank::MatSelect => {
            if f < 3 { os.run.mat_idx = f; os.run.mat_r = 0; os.run.mat_c = 0; os.run.mat_editing = false; os.run.bank = RunBank::MatEdit; }
            else if f == 3 { os.run.input.insert_str("Mat A"); os.run.bank = RunBank::Home; }
            else if f == 4 { os.run.input.insert_str("Mat B"); os.run.bank = RunBank::Home; }
            else { os.run.bank = RunBank::Home; }
        }
        RunBank::MatEdit => {}
    }
}

fn handle_mat_edit(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let m = &mut os.ctx.matrices[os.run.mat_idx];
    match key {
        KeyId::Exit => { if os.run.mat_editing { os.run.mat_editing = false; } else { os.run.bank = RunBank::Home; } }
        KeyId::Up => { os.run.mat_editing = false; os.run.mat_r = (os.run.mat_r + m.rows - 1) % m.rows; }
        KeyId::Down => { os.run.mat_editing = false; os.run.mat_r = (os.run.mat_r + 1) % m.rows; }
        KeyId::Left => { os.run.mat_editing = false; os.run.mat_c = (os.run.mat_c + m.cols - 1) % m.cols; }
        KeyId::Right => { os.run.mat_editing = false; os.run.mat_c = (os.run.mat_c + 1) % m.cols; }
        KeyId::F1 => { *m = crate::math::Matrix::zeros(2, 2); os.run.mat_r = 0; os.run.mat_c = 0; }
        KeyId::F2 => { *m = crate::math::Matrix::zeros(3, 3); os.run.mat_r = 0; os.run.mat_c = 0; }
        KeyId::Del => if os.run.mat_editing { os.run.mat_edit.backspace(); },
        KeyId::Exe => {
            if os.run.mat_editing {
                if let Ok(v) = os.run.mat_edit.buf.trim().parse::<f64>() { m.set(os.run.mat_r, os.run.mat_c, v); }
                os.run.mat_editing = false;
                os.run.mat_c = (os.run.mat_c + 1) % m.cols;
                if os.run.mat_c == 0 { os.run.mat_r = (os.run.mat_r + 1) % m.rows; }
            } else { os.run.mat_edit.clear(); os.run.mat_editing = true; }
        }
        _ => if let Some(tok) = key_to_token(key, shift, alpha) {
            if !os.run.mat_editing { os.run.mat_edit.clear(); os.run.mat_editing = true; }
            os.run.mat_edit.insert_str(tok);
        },
    }
}

pub fn render_run_matrix(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    if os.run.bank == RunBank::MatEdit {
        let m = &os.ctx.matrices[os.run.mat_idx];
        let name = (b'A' + os.run.mat_idx as u8) as char;
        c.draw_text(10, BODY_Y + 6, &format!("Mat {} ({}×{})", name, m.rows, m.cols), CASIO_BLUE_DARK, 1);
        for r in 0..m.rows {
            for col in 0..m.cols {
                let (x, y) = (18 + (col as i32) * 116, BODY_Y + 28 + (r as i32) * 28);
                let sel = r == os.run.mat_r && col == os.run.mat_c;
                c.fill_rect(x, y, 108, 22, if sel { CASIO_BLUE } else { ROW_ALT });
                c.stroke_rect(x, y, 108, 22, CARD_BORDER);
                let txt = if sel && os.run.mat_editing { format!("{}_", os.run.mat_edit.buf) } else { format_f64(m.get(r, col), os.setup.display_fmt) };
                c.draw_text_right(x + 102, y + 6, &txt, if sel { WHITE } else { BLACK }, 1);
            }
        }
        draw_softkey_bar(c, &[SoftKey::action("2×2"), SoftKey::action("3×3"), None, None, None, SoftKey::action("EXIT")]);
        return;
    }

    // Show last 3 history entries on authentic Casio pure-white sheet + active input line
    let visible = os.run.history.len().min(3);
    let start = os.run.history.len() - visible;
    for (idx, entry) in os.run.history[start..].iter().enumerate() {
        let y = BODY_Y + 2 + (idx as i32) * 42;
        if os.setup.math_io && has_math_frac(&entry.expr) {
            draw_math_line(c, 8, y + 14, 240, &entry.expr, None, 1, BLACK, CASIO_BLUE);
        } else {
            c.draw_text(8, y + 2, &entry.expr, BLACK, 1);
        }
        match &entry.result {
            Ok(v) => {
                let mixed = entry.mixed_override.unwrap_or(os.setup.mixed_frac);
                let exact_math = if os.setup.math_io && !entry.force_decimal {
                    match v {
                        Value::Exact(r) if r.den > 1 => Some(format_rational_math(*r, mixed)),
                        Value::Real(x) => exact_real_math(*x, mixed),
                        Value::Complex(re, im) if im.abs() > 1e-10 => {
                            let er = exact_root_from_f64(*re, *im, mixed, os.setup.display_fmt);
                            if er.math_str != er.dec_str { Some(er.math_str) } else { None }
                        }
                        _ => None,
                    }
                } else { None };
                if let Some(m) = exact_math {
                    draw_math_right(c, 374, y + 22, &m, 2, BLACK);
                } else {
                    let s = format_value(v, mixed, entry.force_decimal, os.setup.display_fmt);
                    c.draw_text_right(374, y + 14, &s, BLACK, 2);
                }
            }
            Err(err) => c.draw_text_right(374, y + 16, err, CASIO_RED, 1),
        }
        for dx in (8..376).step_by(4) { c.fill_rect(dx, y + 39, 2, 1, GRID_LIGHT); }
    }

    // Active 2D input line (clean Casio white sheet with subtle left focus bar)
    let iy = SOFTKEY_Y - 38;
    c.fill_rect(4, iy, 376, 36, WHITE);
    c.fill_rect(4, iy, 3, 36, CASIO_BLUE);
    c.fill_rect(4, iy, 376, 1, GRID_LIGHT);
    let cur = if (os.frame_counter / 24) % 2 == 0 { Some(os.run.input.cursor) } else { None };
    draw_math_line(c, 12, iy + 18, 360, &os.run.input.buf, cur, 2, BLACK, CASIO_BLUE);

    let sk = match os.run.bank {
        RunBank::Home => [SoftKey::action("JUMP"), SoftKey::folder("DEL"), SoftKey::folder("MAT"), SoftKey::folder("MATH"), SoftKey::folder("OPTN"), SoftKey::folder("VARS")],
        RunBank::Del => [SoftKey::action("DEL-L"), SoftKey::action("DEL-A"), None, None, None, None],
        RunBank::Math => [SoftKey::action("d/dx"), SoftKey::action("∫dx"), SoftKey::action("logab"), SoftKey::action("Abs"), SoftKey::action("Mat"), None],
        RunBank::Optn1 => [SoftKey::action("Det"), SoftKey::action("Trn"), SoftKey::action("i"), SoftKey::action("d/dx"), SoftKey::action("∫dx"), SoftKey::folder("▸")],
        RunBank::Optn2 => [SoftKey::action("sinh"), SoftKey::action("nPr"), SoftKey::action("nCr"), SoftKey::action("!"), SoftKey::action("Abs"), SoftKey::folder("▸")],
        RunBank::Vars => [SoftKey::action("Y1"), SoftKey::action("Y2"), SoftKey::action("Y3"), SoftKey::action("Y4"), SoftKey::action("Y5"), SoftKey::action("Y6")],
        RunBank::MatSelect => [SoftKey::action("Ed A"), SoftKey::action("Ed B"), SoftKey::action("Ed C"), SoftKey::action("MatA"), SoftKey::action("MatB"), None],
        RunBank::MatEdit => [None; 6],
    };
    draw_softkey_bar(c, &sk);
}
