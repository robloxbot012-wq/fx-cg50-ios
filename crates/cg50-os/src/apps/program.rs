use sh7305_core::KeyId;

use crate::display::*;
use crate::math::{eval_expr, format_value, ops::val_as_real, EvalContext};
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

const VISIBLE_LINES: usize = 6;
const MAX_CODE_CHARS: usize = 44;
const HDR_H: i32 = 20;
const BOX_X: i32 = 6;
const BOX_Y: i32 = BODY_Y + HDR_H + 4; // 48
const BOX_W: i32 = 372;
const ROW_H: i32 = 23;
const BOX_H: i32 = (VISIBLE_LINES as i32) * ROW_H + 1; // 139 -> y = 48..187
const GUTTER_W: i32 = 28;

fn insert_snippet_line(os: &mut Cg50Os, snippet: &str) {
    if os.extras.prog_lines.is_empty() {
        os.extras.prog_lines.push(snippet.into());
        os.extras.prog_row = 0;
        return;
    }
    let idx = os.extras.prog_row.min(os.extras.prog_lines.len() - 1);
    if os.extras.prog_lines[idx].trim().is_empty() {
        os.extras.prog_lines[idx] = snippet.into();
        os.extras.prog_row = idx;
    } else {
        let pos = idx + 1;
        os.extras.prog_lines.insert(pos, snippet.into());
        os.extras.prog_row = pos;
    }
}

pub fn handle_prog_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.prog_running {
        match key {
            KeyId::Exit | KeyId::Exe | KeyId::F6 | KeyId::AcOn => {
                os.extras.prog_running = false;
            }
            KeyId::F1 => {
                run_basic_prog(os);
            }
            _ => {}
        }
        return;
    }

    if os.extras.prog_editing {
        match key {
            KeyId::Exit => os.extras.prog_editing = false,
            KeyId::Left => os.extras.prog_edit.move_left(),
            KeyId::Right => os.extras.prog_edit.move_right(),
            KeyId::Up => os.extras.prog_edit.cursor = 0,
            KeyId::Down => os.extras.prog_edit.cursor = os.extras.prog_edit.char_len(),
            KeyId::Del => {
                if shift {
                    os.extras.prog_edit.delete_at();
                } else {
                    os.extras.prog_edit.backspace();
                }
            }
            KeyId::AcOn | KeyId::F6 => os.extras.prog_edit.clear(),
            KeyId::Exe => {
                let text = os.extras.prog_edit.buf.trim_end().to_string();
                if os.extras.prog_lines.is_empty() {
                    os.extras.prog_lines.push(text);
                    os.extras.prog_row = 0;
                } else {
                    let row = os.extras.prog_row.min(os.extras.prog_lines.len() - 1);
                    os.extras.prog_lines[row] = text;
                    os.extras.prog_row = row;
                }
                os.extras.prog_editing = false;
            }
            KeyId::F1 => os.extras.prog_edit.insert_str("For "),
            KeyId::F2 => os.extras.prog_edit.insert_str(" To "),
            KeyId::F3 => os.extras.prog_edit.insert_str("Next"),
            KeyId::F4 => os.extras.prog_edit.insert_str("Disp "),
            KeyId::F5 => os.extras.prog_edit.insert_str("→"),
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.extras.prog_edit.insert_str(tok);
                }
            }
        }
        return;
    }

    let len = os.extras.prog_lines.len();
    if len > 0 && os.extras.prog_row >= len {
        os.extras.prog_row = len - 1;
    }

    match key {
        KeyId::Up => {
            if len > 0 {
                os.extras.prog_row = (os.extras.prog_row + len - 1) % len;
            }
        }
        KeyId::Down => {
            if len > 0 {
                os.extras.prog_row = (os.extras.prog_row + 1) % len;
            }
        }
        KeyId::F1 | KeyId::Exe => {
            run_basic_prog(os);
            os.extras.prog_running = true;
        }
        KeyId::F2 => {
            if os.extras.prog_lines.is_empty() {
                os.extras.prog_lines.push(String::new());
                os.extras.prog_row = 0;
            }
            let row = os.extras.prog_row.min(os.extras.prog_lines.len() - 1);
            let cur = os.extras.prog_lines[row].clone();
            os.extras.prog_edit.set(&cur);
            os.extras.prog_editing = true;
        }
        KeyId::F3 => {
            let pos = if os.extras.prog_lines.is_empty() {
                0
            } else {
                os.extras.prog_row.min(os.extras.prog_lines.len() - 1) + 1
            };
            os.extras.prog_lines.insert(pos, String::new());
            os.extras.prog_row = pos;
            os.extras.prog_edit.clear();
            os.extras.prog_editing = true;
        }
        KeyId::F4 | KeyId::Del => {
            if os.extras.prog_row < os.extras.prog_lines.len() {
                os.extras.prog_lines.remove(os.extras.prog_row);
                if os.extras.prog_lines.is_empty() {
                    os.extras.prog_row = 0;
                } else if os.extras.prog_row >= os.extras.prog_lines.len() {
                    os.extras.prog_row = os.extras.prog_lines.len() - 1;
                }
            }
        }
        KeyId::F5 => insert_snippet_line(os, "For 1→I To 5"),
        KeyId::F6 => insert_snippet_line(os, "Disp I"),
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                if os.extras.prog_lines.is_empty() {
                    os.extras.prog_lines.push(String::new());
                    os.extras.prog_row = 0;
                }
                os.extras.prog_edit.set(tok);
                os.extras.prog_editing = true;
            }
        }
    }
}

fn split_keyword_ci<'a>(s: &'a str, kw: &str) -> Option<(&'a str, &'a str)> {
    let s_up = s.to_ascii_uppercase();
    let kw_up = kw.to_ascii_uppercase();
    let idx = s_up.find(&kw_up)?;
    Some((&s[..idx], &s[idx + kw.len()..]))
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
    {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

fn find_matching_next(lines: &[String], for_pc: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, line) in lines.iter().enumerate().skip(for_pc + 1) {
        let t = line.trim();
        if strip_prefix_ci(t, "For ").is_some() {
            depth += 1;
        } else if t.eq_ignore_ascii_case("Next") {
            if depth == 0 {
                return Some(idx);
            }
            depth -= 1;
        }
    }
    None
}

fn run_basic_prog(os: &mut Cg50Os) {
    os.extras.prog_out.clear();
    let lines = os.extras.prog_lines.clone();
    let (mut pc, mut loop_stack): (usize, Vec<(usize, usize, f64, f64)>) = (0, Vec::new());

    for _ in 0..500 {
        if pc >= lines.len() {
            break;
        }
        let l = lines[pc].trim();
        if l.is_empty() || l.starts_with('\'') {
            pc += 1;
            continue;
        }
        if l.eq_ignore_ascii_case("ClrText") {
            os.extras.prog_out.clear();
            pc += 1;
            continue;
        }
        if let Some(rest) = strip_prefix_ci(l, "For ") {
            if let Some((init, tail)) = split_keyword_ci(rest, " To ") {
                let (to_s, step_s) = match split_keyword_ci(tail, " Step ") {
                    Some((a, b)) => (a.trim(), Some(b.trim())),
                    None => (tail.trim(), None),
                };
                let init_res = eval_expr(init.trim(), &mut os.ctx).and_then(|v| val_as_real(&v));
                let end_res = eval_expr(to_s, &mut os.ctx).and_then(|v| val_as_real(&v));
                let step_res = match step_s {
                    Some(st) => eval_expr(st, &mut os.ctx).and_then(|v| val_as_real(&v)),
                    None => Ok(1.0),
                };
                match (init_res, end_res, step_res) {
                    (Ok(start_v), Ok(end_v), Ok(step_v)) => {
                        let var = init
                            .rsplit_once('→')
                            .and_then(|(_, v)| EvalContext::var_index(v.trim()))
                            .unwrap_or(8);
                        os.ctx.vars[var] = start_v;
                        let entered = if step_v >= 0.0 {
                            start_v <= end_v + 1e-12
                        } else {
                            start_v >= end_v - 1e-12
                        };
                        if entered {
                            loop_stack.push((pc, var, end_v, step_v));
                            pc += 1;
                        } else if let Some(next_pc) = find_matching_next(&lines, pc) {
                            pc = next_pc + 1;
                        } else {
                            pc += 1;
                        }
                    }
                    (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                        os.extras.prog_out.push(e.into());
                        break;
                    }
                }
            } else {
                os.extras.prog_out.push("Syntax ERROR".into());
                break;
            }
            continue;
        }
        if l.eq_ignore_ascii_case("Next") {
            if let Some(&(for_pc, var, end_v, step_v)) = loop_stack.last() {
                os.ctx.vars[var] += step_v;
                let cont = if step_v >= 0.0 {
                    os.ctx.vars[var] <= end_v + 1e-12
                } else {
                    os.ctx.vars[var] >= end_v - 1e-12
                };
                if cont {
                    pc = for_pc + 1;
                    continue;
                }
                loop_stack.pop();
            }
            pc += 1;
            continue;
        }
        if let Some(arg) = strip_prefix_ci(l, "Disp ") {
            let arg = arg.trim();
            if arg.is_empty() {
                os.extras.prog_out.push(String::new());
            } else if arg.starts_with('"') && arg.ends_with('"') && arg.len() >= 2 {
                os.extras.prog_out.push(arg[1..arg.len() - 1].to_string());
            } else {
                match eval_expr(arg, &mut os.ctx) {
                    Ok(v) => os.extras.prog_out.push(format_value(
                        &v,
                        os.setup.mixed_frac,
                        false,
                        os.setup.display_fmt,
                    )),
                    Err(e) => {
                        os.extras.prog_out.push(e.into());
                        break;
                    }
                }
            }
            pc += 1;
            continue;
        }
        if l.starts_with('"') && l.ends_with('"') && l.len() >= 2 {
            os.extras.prog_out.push(l[1..l.len() - 1].to_string());
            pc += 1;
            continue;
        }
        match eval_expr(l, &mut os.ctx) {
            Ok(v) if !l.contains('→') => os.extras.prog_out.push(format_value(
                &v,
                os.setup.mixed_frac,
                false,
                os.setup.display_fmt,
            )),
            Err(e) => {
                os.extras.prog_out.push(e.into());
                break;
            }
            _ => {}
        }
        pc += 1;
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    if max_chars <= 1 {
        return "▸".into();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('▸');
    out
}

fn visible_edit_window(buf: &str, cursor: usize, max_chars: usize) -> (String, usize) {
    let chars: Vec<char> = buf.chars().collect();
    let cur = cursor.min(chars.len());
    let win_start = if chars.len() <= max_chars {
        0
    } else if cur + 2 > max_chars {
        (cur + 2 - max_chars).min(chars.len() - max_chars)
    } else {
        0
    };
    let win_end = (win_start + max_chars).min(chars.len());
    let slice: String = chars[win_start..win_end].iter().collect();
    (slice, cur.saturating_sub(win_start))
}

fn draw_subheader(c: &mut Canvas, left: &str, right: &str) {
    c.fill_vgradient(0, BODY_Y, 384, HDR_H - 1, STATUS_TOP, ROW_ALT);
    c.fill_rect(0, BODY_Y + HDR_H - 1, 384, 1, SOFTKEY_BORDER);
    c.draw_text(8, BODY_Y + 6, left, CASIO_BLUE_DARK, 1);
    if !right.is_empty() {
        c.draw_text_right(376, BODY_Y + 6, right, INK_MUTED, 1);
    }
}

fn render_output(os: &Cg50Os, c: &mut Canvas) {
    draw_subheader(c, "Program Output: DEMO", "EXE/EXIT");
    c.fill_rect(BOX_X, BOX_Y, BOX_W, BOX_H, WHITE);
    c.stroke_rect(BOX_X, BOX_Y, BOX_W, BOX_H, SOFTKEY_BORDER);

    let out = &os.extras.prog_out;
    if out.len() <= 3 {
        for (i, line) in out.iter().enumerate() {
            let y = BOX_Y + 12 + (i as i32) * 28;
            let is_err = line.contains("ERROR") || line.contains("ERR");
            let is_num = !is_err
                && !line.is_empty()
                && line.chars().all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+' | 'i' | '⌟' | '×' | '^'));
            if is_err {
                c.draw_text(BOX_X + 12, y + 4, &truncate_chars(line, 44), CASIO_RED, 1);
            } else if is_num && line.chars().count() <= 22 {
                c.draw_text_right(BOX_X + BOX_W - 12, y, line, BLACK, 2);
            } else if line.chars().count() <= 22 {
                c.draw_text(BOX_X + 12, y, line, BLACK, 2);
            } else {
                c.draw_text(BOX_X + 12, y + 4, &truncate_chars(line, 46), BLACK, 1);
            }
            for dx in (BOX_X + 8..BOX_X + BOX_W - 8).step_by(4) {
                c.fill_rect(dx, y + 23, 2, 1, GRID_LIGHT);
            }
        }
    } else {
        let start = out.len().saturating_sub(6);
        for (i, line) in out[start..].iter().enumerate() {
            let y = BOX_Y + 6 + (i as i32) * 17;
            if i % 2 == 1 {
                c.fill_rect(BOX_X + 1, y - 2, BOX_W - 2, 17, ROW_ALT);
            }
            let is_err = line.contains("ERROR") || line.contains("ERR");
            let col = if is_err { CASIO_RED } else { BLACK };
            c.draw_text(BOX_X + 10, y + 2, &truncate_chars(line, 48), col, 1);
        }
    }

    // Authentic Casio "- Done -" completion footer inside output box
    let done_y = BOX_Y + BOX_H - 22;
    c.fill_rect(BOX_X + 1, done_y, BOX_W - 2, 1, GRID_LIGHT);
    c.fill_rect(BOX_X + 1, done_y + 1, BOX_W - 2, 20, ROW_ALT);
    c.draw_text_right(BOX_X + BOX_W - 10, done_y + 7, "- Done -", CASIO_BLUE_DARK, 1);

    draw_softkey_bar(
        c,
        &[
            SoftKey::action("RUN"),
            None,
            None,
            None,
            None,
            SoftKey::action("EXIT"),
        ],
    );
}

pub fn render_prog(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    if os.extras.prog_running {
        render_output(os, c);
        return;
    }

    let total = os.extras.prog_lines.len();
    let cur_row = if total == 0 { 0 } else { os.extras.prog_row.min(total - 1) };
    let right_lbl = if total == 0 {
        "0 lines".to_string()
    } else if os.extras.prog_editing {
        format!("EDIT Ln {}/{}", cur_row + 1, total)
    } else {
        format!("Ln {}/{}", cur_row + 1, total)
    };
    draw_subheader(c, "Casio-BASIC: DEMO", &right_lbl);

    c.fill_rect(BOX_X, BOX_Y, BOX_W, BOX_H, WHITE);

    let top_row = if total <= VISIBLE_LINES {
        0
    } else {
        cur_row.saturating_sub(VISIBLE_LINES - 1).min(total - VISIBLE_LINES)
    };

    for vis_i in 0..VISIBLE_LINES {
        let ry = BOX_Y + (vis_i as i32) * ROW_H;
        let idx = top_row + vis_i;
        let has_line = idx < total;
        let sel = has_line && idx == cur_row;

        // Line-number gutter
        c.fill_rect(
            BOX_X + 1,
            ry + 1,
            GUTTER_W - 1,
            ROW_H - 1,
            if sel { CASIO_BLUE_LIGHT } else { ROW_ALT },
        );
        if sel {
            c.fill_rect(BOX_X + GUTTER_W - 2, ry + 1, 2, ROW_H - 1, CASIO_BLUE);
        }
        if has_line {
            c.draw_text_centered(
                BOX_X + GUTTER_W / 2,
                ry + 8,
                &format!("{}", idx + 1),
                if sel { CASIO_BLUE_DARK } else { INK_MUTED },
                1,
            );
        }

        // Code cell
        let code_x = BOX_X + GUTTER_W + 1;
        let code_w = BOX_W - GUTTER_W - 2;
        if sel && os.extras.prog_editing {
            c.fill_rect(code_x, ry + 1, code_w, ROW_H - 1, WHITE);
            c.stroke_rect(code_x, ry + 1, code_w, ROW_H - 1, CASIO_BLUE);
            c.fill_rect(code_x + 1, ry + 2, 2, ROW_H - 3, CASIO_BLUE);
            let (vis, cur_rel) = visible_edit_window(&os.extras.prog_edit.buf, os.extras.prog_edit.cursor, MAX_CODE_CHARS);
            let text_x = code_x + 7;
            c.draw_text(text_x, ry + 8, &vis, BLACK, 1);
            let prefix: String = vis.chars().take(cur_rel).collect();
            let cur_x = text_x + Canvas::measure_text(&prefix, 1);
            if (os.frame_counter / 24) % 2 == 0 {
                let bar_x = if cur_rel > 0 { cur_x - 1 } else { cur_x };
                c.fill_rect(bar_x, ry + 5, 2, 13, CASIO_BLUE_DARK);
            } else {
                c.fill_rect(cur_x, ry + 17, 6, 2, CASIO_BLUE);
            }
        } else if sel {
            c.fill_rect(code_x, ry + 1, code_w, ROW_H - 1, CASIO_BLUE_DARK);
            let shown = truncate_chars(&os.extras.prog_lines[idx], MAX_CODE_CHARS);
            c.draw_text(code_x + 6, ry + 8, &shown, WHITE, 1);
        } else if has_line {
            c.fill_rect(code_x, ry + 1, code_w, ROW_H - 1, WHITE);
            let shown = truncate_chars(&os.extras.prog_lines[idx], MAX_CODE_CHARS);
            c.draw_text(code_x + 6, ry + 8, &shown, BLACK, 1);
        } else {
            c.fill_rect(code_x, ry + 1, code_w, ROW_H - 1, WHITE);
            if total == 0 && vis_i == 0 {
                c.draw_text(code_x + 8, ry + 8, "(Empty - F3 ADD or F2 EDIT)", INK_MUTED, 1);
            }
        }

        if vis_i + 1 < VISIBLE_LINES {
            c.fill_rect(BOX_X + 1, ry + ROW_H, BOX_W - 2, 1, CARD_BORDER);
        }
    }

    // Gutter divider and crisp outer table border
    c.fill_rect(BOX_X + GUTTER_W, BOX_Y, 1, BOX_H, SOFTKEY_BORDER);
    c.stroke_rect(BOX_X, BOX_Y, BOX_W, BOX_H, SOFTKEY_BORDER);

    // Subtle right-edge scrollbar when program exceeds 6 lines
    if total > VISIBLE_LINES {
        let track_x = 380;
        let track_h = BOX_H - 2;
        c.fill_rect(track_x, BOX_Y + 1, 2, track_h, GRID_LIGHT);
        let thumb_h = ((VISIBLE_LINES as i32) * track_h / (total as i32)).max(14);
        let max_off = (total - VISIBLE_LINES) as i32;
        let thumb_y = BOX_Y + 1 + ((top_row as i32) * (track_h - thumb_h)) / max_off.max(1);
        c.fill_rect(track_x, thumb_y, 2, thumb_h, CASIO_BLUE);
    }

    if os.extras.prog_editing {
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("For"),
                SoftKey::action("To"),
                SoftKey::action("Next"),
                SoftKey::action("Disp"),
                SoftKey::action("→"),
                SoftKey::action("CLR"),
            ],
        );
    } else {
        draw_softkey_bar(
            c,
            &[
                SoftKey::selected("RUN"),
                SoftKey::action("EDIT"),
                SoftKey::action("ADD"),
                SoftKey::action("DEL"),
                SoftKey::action("FOR"),
                SoftKey::action("DISP"),
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sh7305_core::HostWallClock;

    fn new_prog_os() -> Cg50Os {
        let mut os = Cg50Os::new(HostWallClock::default());
        os.set_key(KeyId::Log, true); // App [B] Program
        os.set_key(KeyId::Log, false);
        os.step_frame();
        os
    }

    fn tap(os: &mut Cg50Os, key: KeyId) {
        os.set_key(key, true);
        os.set_key(key, false);
        os.step_frame();
    }

    #[test]
    fn program_run_disp_f6_exit_and_empty_delete_safe() {
        let mut os = new_prog_os();

        // Run default DEMO program -> outputs "15", F6 EXIT returns to editor
        tap(&mut os, KeyId::F1);
        assert!(os.extras.prog_running);
        assert_eq!(os.extras.prog_out, vec!["15"]);
        tap(&mut os, KeyId::F6);
        assert!(!os.extras.prog_running);

        // Insert "Disp I" inside loop via F6 DISP after moving to line 3 ("S+I→S")
        tap(&mut os, KeyId::Down);
        tap(&mut os, KeyId::Down);
        tap(&mut os, KeyId::F6);
        assert_eq!(os.extras.prog_lines[3], "Disp I");
        tap(&mut os, KeyId::F1);
        assert!(os.extras.prog_running);
        assert_eq!(os.extras.prog_out, vec!["1", "2", "3", "4", "5", "15"]);
        tap(&mut os, KeyId::F6);
        assert!(!os.extras.prog_running);

        // Delete every line with F4 DEL -> empty list must NOT panic on F2 EDIT or Up/Down
        for _ in 0..8 {
            tap(&mut os, KeyId::F4);
        }
        assert!(os.extras.prog_lines.is_empty());
        tap(&mut os, KeyId::Up);
        tap(&mut os, KeyId::Down);
        tap(&mut os, KeyId::F2);
        assert!(os.extras.prog_editing);
        assert_eq!(os.extras.prog_lines.len(), 1);
        tap(&mut os, KeyId::F4); // "Disp "
        tap(&mut os, KeyId::Key7);
        tap(&mut os, KeyId::Left);
        tap(&mut os, KeyId::Key4); // "Disp 47"
        assert_eq!(os.extras.prog_edit.buf, "Disp 47");
        tap(&mut os, KeyId::Del); // "Disp 7"
        tap(&mut os, KeyId::Right);
        tap(&mut os, KeyId::Exe);
        assert!(!os.extras.prog_editing);
        assert_eq!(os.extras.prog_lines[0], "Disp 7");
        tap(&mut os, KeyId::F1);
        assert_eq!(os.extras.prog_out, vec!["7"]);
    }
}
