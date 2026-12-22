use sh7305_core::KeyId;

use crate::display::*;
use crate::math::{eval_expr, exact_real_math, format_f64, format_rational_math, format_value, Value};
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub fn handle_eact_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.extras.eact_editing {
        match key {
            KeyId::Exit | KeyId::F5 => os.extras.eact_editing = false,
            KeyId::Del => os.extras.eact_edit.backspace(),
            KeyId::Exe | KeyId::F6 => {
                if os.extras.eact_row < os.extras.eact_lines.len() {
                    os.extras.eact_lines[os.extras.eact_row] = os.extras.eact_edit.buf.clone();
                }
                os.extras.eact_editing = false;
            }
            KeyId::Left => os.extras.eact_edit.move_left(),
            KeyId::Right => os.extras.eact_edit.move_right(),
            KeyId::AcOn | KeyId::F4 => os.extras.eact_edit.clear(),
            KeyId::F1 => os.extras.eact_edit.insert_str("⌟"),
            KeyId::F2 => os.extras.eact_edit.insert_str("²"),
            KeyId::F3 => os.extras.eact_edit.insert_str("√("),
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.extras.eact_edit.insert_str(tok);
                }
            }
        }
        return;
    }

    let n = os.extras.eact_lines.len().max(1);
    match key {
        KeyId::Up => os.extras.eact_row = (os.extras.eact_row + n - 1) % n,
        KeyId::Down => os.extras.eact_row = (os.extras.eact_row + 1) % n,
        KeyId::F1 | KeyId::Exe => {
            if let Some(line) = os.extras.eact_lines.get(os.extras.eact_row) {
                os.extras.eact_edit.set(line);
                os.extras.eact_editing = true;
            }
        }
        KeyId::F2 => {
            os.extras.eact_lines.push("0".into());
            os.extras.eact_row = os.extras.eact_lines.len() - 1;
        }
        KeyId::F3 => {
            if os.extras.eact_lines.len() > 1 {
                os.extras.eact_lines.remove(os.extras.eact_row);
                if os.extras.eact_row >= os.extras.eact_lines.len() {
                    os.extras.eact_row = os.extras.eact_lines.len() - 1;
                }
            }
        }
        KeyId::F4 => {
            if let Some(line) = os.extras.eact_lines.get_mut(os.extras.eact_row) {
                *line = "0".into();
            }
        }
        KeyId::F6 => {
            // CALC: evaluate all strips and store formatted results back
            let mut tmp = os.ctx.clone();
            for i in 0..os.extras.eact_lines.len() {
                if let Ok(v) = eval_expr(&os.extras.eact_lines[i], &mut tmp) {
                    os.extras.eact_lines[i] =
                        format_value(&v, os.setup.mixed_frac, false, os.setup.display_fmt);
                }
            }
        }
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                if let Some(line) = os.extras.eact_lines.get(os.extras.eact_row) {
                    os.extras.eact_edit.set(line);
                    os.extras.eact_edit.insert_str(tok);
                    os.extras.eact_editing = true;
                }
            }
        }
    }
}

fn format_strip_result(os: &Cg50Os, val: &Value) -> String {
    if os.setup.math_io {
        match val {
            Value::Exact(r) => format_rational_math(*r, os.setup.mixed_frac),
            Value::Real(x) => exact_real_math(*x, os.setup.mixed_frac)
                .unwrap_or_else(|| format_f64(*x, os.setup.display_fmt)),
            _ => format_value(val, os.setup.mixed_frac, false, os.setup.display_fmt),
        }
    } else {
        format_value(val, os.setup.mixed_frac, false, os.setup.display_fmt)
    }
}

fn slice_visible_expr(text: &str, cursor: Option<usize>, max_chars: usize) -> (String, Option<String>) {
    let chars: Vec<char> = text.chars().collect();
    let total = chars.len();
    match cursor {
        None => {
            if total <= max_chars {
                (text.to_string(), None)
            } else {
                let mut vis: String = chars.iter().take(max_chars.saturating_sub(1)).collect();
                vis.push('▸');
                (vis, None)
            }
        }
        Some(cur) => {
            let cur = cur.min(total);
            if total <= max_chars {
                let prefix: String = chars[..cur].iter().collect();
                (text.to_string(), Some(prefix))
            } else {
                let win = max_chars.saturating_sub(1).max(1);
                let start = if cur > win { cur - win } else { 0 };
                let end = (start + win).min(total);
                let mut vis = String::new();
                let mut prefix = String::new();
                if start > 0 {
                    vis.push('◀');
                    prefix.push('◀');
                }
                for (offset, &ch) in chars[start..end].iter().enumerate() {
                    vis.push(ch);
                    if start + offset < cur {
                        prefix.push(ch);
                    }
                }
                (vis, Some(prefix))
            }
        }
    }
}

pub fn render_eact(os: &Cg50Os, c: &mut Canvas) {
    // Authentic Casio eActivity header bar
    c.fill_vgradient(0, BODY_Y, 384, 20, CASIO_BLUE, CASIO_BLUE_DARK);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CASIO_BLUE_DEEP);
    c.draw_text(10, BODY_Y + 6, "eAct:WORKBOOK", WHITE, 1);
    if os.extras.eact_editing {
        let edit_tag = format!("EDIT Strip {}", os.extras.eact_row + 1);
        c.draw_text_right(374, BODY_Y + 6, &edit_tag, SHIFT_YELLOW, 1);
    } else {
        let strip_count = format!("{} strips", os.extras.eact_lines.len());
        c.draw_text_right(374, BODY_Y + 6, &strip_count, CASIO_BLUE_LIGHT, 1);
    }

    // Body background
    c.fill_rect(0, BODY_Y + 21, 384, BODY_H - 21, WHITE);

    let mut tmp = os.ctx.clone();
    let visible_rows = 5usize;
    let card_h = 27;
    let row_height = 29;
    let scroll = os.extras.eact_row.saturating_sub(visible_rows - 1);

    // Evaluate prior off-screen strips so variable assignments stay consistent
    for line in os.extras.eact_lines.iter().take(scroll) {
        let _ = eval_expr(line, &mut tmp);
    }

    for (vis_idx, line) in os.extras.eact_lines.iter().skip(scroll).take(visible_rows).enumerate() {
        let i = scroll + vis_idx;
        let y = BODY_Y + 22 + (vis_idx as i32) * row_height;
        let is_selected = i == os.extras.eact_row;
        let is_editing = is_selected && os.extras.eact_editing;

        // Row card (27px tall gives 2px top/bottom padding around stacked fractions)
        let bg_color = if is_selected { CASIO_BLUE_LIGHT } else if vis_idx % 2 == 1 { ROW_ALT } else { WHITE };
        c.fill_rect(6, y, 372, card_h, bg_color);
        c.stroke_rect(6, y, 372, card_h, if is_selected { CASIO_BLUE } else { CARD_BORDER });

        // Strip number & crisp "Calc" badge
        c.draw_text(10, y + 10, &format!("{}:", i + 1), if is_selected { CASIO_BLUE_DARK } else { INK_MUTED }, 1);
        c.fill_vgradient(26, y + 6, 34, 15, CASIO_BLUE_SHEEN, CASIO_BLUE_DARK);
        c.stroke_rect(26, y + 6, 34, 15, CASIO_BLUE_DEEP);
        c.draw_text(29, y + 10, "Calc", WHITE, 1);

        // Expression text with Canvas::measure_text-aligned cursor bar when editing
        let active_expr = if is_editing {
            os.extras.eact_edit.buf.as_str()
        } else {
            line.as_str()
        };
        let expr_x = 66;
        let cur_opt = if is_editing { Some(os.extras.eact_edit.cursor) } else { None };
        let (vis_expr, cur_prefix) = slice_visible_expr(active_expr, cur_opt, 24);
        c.draw_text(expr_x, y + 10, &vis_expr, BLACK, 1);
        if let Some(prefix) = cur_prefix {
            let cur_x = expr_x + Canvas::measure_text(&prefix, 1);
            c.fill_rect(cur_x, y + 8, 2, 11, CASIO_BLUE);
        }

        // Right-aligned exact Natural Display result (cy = y + 14 centers both text & stacked fractions)
        match eval_expr(active_expr, &mut tmp) {
            Ok(v) => {
                let result = format_strip_result(os, &v);
                draw_math_right(c, 372, y + 14, &result, 1, CASIO_BLUE_DARK);
            }
            Err(e) => {
                c.draw_text_right(372, y + 10, e, CASIO_RED, 1);
            }
        }
    }

    if os.extras.eact_editing {
        draw_softkey_bar(c, &[
            SoftKey::action("Frac"),
            SoftKey::action("x²"),
            SoftKey::action("√"),
            SoftKey::action("CLR"),
            SoftKey::action("ESC"),
            SoftKey::selected("EXE"),
        ]);
    } else {
        draw_softkey_bar(c, &[
            SoftKey::action("EDIT"),
            SoftKey::action("NEW"),
            SoftKey::action("DEL"),
            SoftKey::action("CLR"),
            None,
            SoftKey::selected("CALC"),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sh7305_core::HostWallClock;

    fn tap(os: &mut Cg50Os, key: KeyId) {
        os.set_key(key, true);
        os.set_key(key, false);
        os.step_frame();
    }

    #[test]
    fn eactivity_edit_softkeys_cursor_and_fraction_padding() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key3); // Open eActivity
        tap(&mut os, KeyId::Down);
        tap(&mut os, KeyId::Down); // Row 2 ("1⌟3+1⌟6")
        assert_eq!(os.extras.eact_row, 2);

        // Verify stacked 1/2 numerator has clean padding below top card border (y = 104, border at 104, blank at 105..106)
        let card_top_y = (BODY_Y + 22 + 2 * 29) as usize;
        let fb = os.framebuffer_rgba();
        let bg = CASIO_BLUE_LIGHT;
        let interior_top_clean = (340..374).all(|x| {
            let off = ((card_top_y + 1) * 384 + x) * 4;
            fb[off..off + 4] == bg
        });
        assert!(interior_top_clean, "stacked fraction numerator must not touch top card border");

        // Enter edit mode, test F4 CLR, F1 Frac, F2 x², F6 EXE commit
        tap(&mut os, KeyId::F1); // EDIT
        assert!(os.extras.eact_editing);
        tap(&mut os, KeyId::F4); // CLR
        assert_eq!(os.extras.eact_edit.buf, "");
        tap(&mut os, KeyId::Key3);
        tap(&mut os, KeyId::F2); // x²
        tap(&mut os, KeyId::F1); // ⌟
        tap(&mut os, KeyId::Key4);
        assert_eq!(os.extras.eact_edit.buf, "3²⌟4");
        tap(&mut os, KeyId::F6); // EXE commits
        assert!(!os.extras.eact_editing);
        assert_eq!(os.extras.eact_lines[2], "3²⌟4");

        // Enter edit mode and cancel with F5 ESC
        tap(&mut os, KeyId::F1);
        tap(&mut os, KeyId::F4);
        tap(&mut os, KeyId::F5); // ESC
        assert!(!os.extras.eact_editing);
        assert_eq!(os.extras.eact_lines[2], "3²⌟4");
    }
}
