use sh7305_core::KeyId;
use crate::display::*;
use crate::math::{eval_expr, format_value};
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub fn handle_eact_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.eact_editing {
        match key {
            KeyId::Exit => os.extras.eact_editing = false, KeyId::Del => os.extras.eact_edit.backspace(),
            KeyId::Exe => { os.extras.eact_lines[os.extras.eact_row] = os.extras.eact_edit.buf.clone(); os.extras.eact_editing = false; }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.extras.eact_edit.insert_str(tok); },
        }
        return;
    }
    let n = os.extras.eact_lines.len().max(1);
    match key {
        KeyId::Up => os.extras.eact_row = (os.extras.eact_row + n - 1) % n,
        KeyId::Down => os.extras.eact_row = (os.extras.eact_row + 1) % n,
        KeyId::F1 | KeyId::Exe => { os.extras.eact_edit.set(&os.extras.eact_lines[os.extras.eact_row]); os.extras.eact_editing = true; }
        KeyId::F2 => { os.extras.eact_lines.push("0".into()); os.extras.eact_row = os.extras.eact_lines.len() - 1; }
        _ => {}
    }
}

pub fn render_eact(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, "eActivity", BLACK, 1);
    let mut tmp = os.ctx.clone();
    for (i, line) in os.extras.eact_lines.iter().take(5).enumerate() {
        let (y, sel) = (BODY_Y + 24 + (i as i32) * 27, i == os.extras.eact_row);
        c.fill_rect(6, y, 372, 24, if sel { CASIO_BLUE_LIGHT } else { WHITE });
        c.fill_rect(6, y + 24, 372, 1, GRID_LIGHT);
        if sel { c.stroke_rect(6, y, 372, 24, CASIO_BLUE); }
        let txt = if sel && os.extras.eact_editing { format!("{}_", os.extras.eact_edit.buf) } else { line.clone() };
        c.draw_text(12, y + 7, &txt, BLACK, 1);
        let res = eval_expr(line, &mut tmp).map(|v| format_value(&v, os.setup.mixed_frac, false, os.setup.display_fmt)).unwrap_or_else(|e| e.into());
        c.draw_text_right(370, y + 7, &res, CASIO_BLUE_DARK, 1);
    }
    draw_softkey_bar(c, &[SoftKey::action("EDIT"), SoftKey::action("NEW"), None, None, None, None]);
}

pub fn handle_prog_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.prog_running { if matches!(key, KeyId::Exit | KeyId::Exe) { os.extras.prog_running = false; } return; }
    if os.extras.prog_editing {
        match key {
            KeyId::Exit => os.extras.prog_editing = false, KeyId::Del => os.extras.prog_edit.backspace(),
            KeyId::Exe => { os.extras.prog_lines[os.extras.prog_row] = os.extras.prog_edit.buf.clone(); os.extras.prog_editing = false; }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.extras.prog_edit.insert_str(tok); },
        }
        return;
    }
    let n = os.extras.prog_lines.len().max(1);
    match key {
        KeyId::Up => os.extras.prog_row = (os.extras.prog_row + n - 1) % n,
        KeyId::Down => os.extras.prog_row = (os.extras.prog_row + 1) % n,
        KeyId::F1 | KeyId::Exe => { run_basic_prog(os); os.extras.prog_running = true; }
        KeyId::F2 => { os.extras.prog_edit.set(&os.extras.prog_lines[os.extras.prog_row]); os.extras.prog_editing = true; }
        KeyId::F3 => { os.extras.prog_lines.push("0".into()); os.extras.prog_row = os.extras.prog_lines.len() - 1; }
        _ => {}
    }
}

fn run_basic_prog(os: &mut Cg50Os) {
    os.extras.prog_out.clear();
    let lines = os.extras.prog_lines.clone();
    let (mut pc, mut loop_stack): (usize, Vec<(usize, usize, f64)>) = (0, Vec::new());
    for _ in 0..500 {
        if pc >= lines.len() { break; }
        let l = lines[pc].trim();
        if let Some(rest) = l.strip_prefix("For ") {
            if let Some((init, to_s)) = rest.split_once(" To ") {
                if let (Ok(_), Ok(end_v)) = (eval_expr(init, &mut os.ctx), eval_expr(to_s, &mut os.ctx).and_then(|v| crate::math::ops::val_as_real(&v))) {
                    let var = init.rsplit_once('→').and_then(|(_, v)| crate::math::EvalContext::var_index(v.trim())).unwrap_or(8);
                    loop_stack.push((pc, var, end_v));
                }
            }
            pc += 1; continue;
        }
        if l == "Next" {
            if let Some(&(for_pc, var, end_v)) = loop_stack.last() {
                os.ctx.vars[var] += 1.0;
                if os.ctx.vars[var] <= end_v { pc = for_pc + 1; continue; }
                loop_stack.pop();
            }
            pc += 1; continue;
        }
        if !l.is_empty() {
            match eval_expr(l, &mut os.ctx) {
                Ok(v) if !l.contains('→') => os.extras.prog_out.push(format_value(&v, os.setup.mixed_frac, false, os.setup.display_fmt)),
                Err(e) => { os.extras.prog_out.push(e.into()); break; }
                _ => {}
            }
        }
        pc += 1;
    }
}

pub fn render_prog(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    if os.extras.prog_running {
        c.draw_text(10, BODY_Y + 8, "Program Output (EXE/EXIT to return)", CASIO_BLUE_DARK, 1);
        for (i, line) in os.extras.prog_out.iter().take(6).enumerate() {
            c.draw_text(14, BODY_Y + 30 + (i as i32) * 22, line, BLACK, 2);
        }
        draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]);
        return;
    }
    c.draw_text(10, BODY_Y + 6, "Casio-BASIC Program: DEMO", CASIO_BLUE_DARK, 1);
    for (i, line) in os.extras.prog_lines.iter().take(6).enumerate() {
        let (y, sel) = (BODY_Y + 24 + (i as i32) * 24, i == os.extras.prog_row);
        c.fill_rect(6, y, 372, 22, if sel { CASIO_BLUE_LIGHT } else { ROW_ALT });
        let txt = if sel && os.extras.prog_editing { format!("{}_", os.extras.prog_edit.buf) } else { line.clone() };
        c.draw_text(12, y + 6, &format!("{}: {}", i + 1, txt), BLACK, 1);
    }
    draw_softkey_bar(c, &[SoftKey::selected("RUN"), SoftKey::action("EDIT"), SoftKey::action("ADD"), None, None, None]);
}

pub fn handle_sys_key(os: &mut Cg50Os, key: KeyId) {
    match key {
        KeyId::F1 => os.extras.sys_tab = 0,
        KeyId::F4 => os.extras.sys_tab = 1,
        KeyId::F5 => os.reset_memory(),
        _ => {}
    }
}

pub fn render_sys(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    if os.extras.sys_tab == 1 {
        c.draw_text(12, BODY_Y + 10, "System Version", CASIO_BLUE_DARK, 1);
        c.draw_text(16, BODY_Y + 34, "Open fx-CG50 Compatible OS v1.0", BLACK, 1);
        c.draw_text(16, BODY_Y + 56, "Hardware Core : Renesas SH7305", INK_MUTED, 1);
        c.draw_text(16, BODY_Y + 78, "Display       : 384x216 Color", INK_MUTED, 1);
        c.draw_text(16, BODY_Y + 100, "Mode          : 100% Offline", CASIO_GREEN, 1);
    } else {
        c.draw_text(12, BODY_Y + 10, "System Manager", CASIO_BLUE_DARK, 1);
        c.draw_text(16, BODY_Y + 38, "F1 : System Overview", BLACK, 1);
        c.draw_text(16, BODY_Y + 62, "F4 : OS & Core Version", BLACK, 1);
        c.draw_text(16, BODY_Y + 86, "F5 : Reset Main Memory", CASIO_RED, 1);
        c.draw_text(16, BODY_Y + 114, &format!("RTC : {:04}-{:02}-{:02} {:02}:{:02}:{:02}", os.clock.year, os.clock.month, os.clock.day, os.clock.hour, os.clock.minute, os.clock.second), INK_MUTED, 1);
    }
    draw_softkey_bar(c, &[SoftKey::action("INFO"), None, None, SoftKey::action("VER"), SoftKey::action("RESET"), None]);
}
