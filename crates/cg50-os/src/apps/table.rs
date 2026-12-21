use sh7305_core::KeyId;
use crate::display::*;
use crate::math::{eval_with_x, format_f64};
use crate::os::app_states::TableView;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

pub fn handle_table_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.table.view == TableView::Set {
        if os.table.editing {
            match key {
                KeyId::Exit => os.table.editing = false,
                KeyId::Del => os.table.edit.backspace(),
                KeyId::AcOn => os.table.edit.clear(),
                KeyId::Exe => {
                    if let Ok(v) = os.table.edit.buf.trim().parse::<f64>() {
                        match os.table.set_row { 0 => os.table.start = v, 1 => os.table.end = v, _ => os.table.step = v.abs().max(0.05) }
                    }
                    os.table.editing = false; os.table.set_row = (os.table.set_row + 1) % 3;
                }
                _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.table.edit.insert_str(tok); },
            }
            return;
        }
        match key {
            KeyId::Up => os.table.set_row = (os.table.set_row + 2) % 3,
            KeyId::Down => os.table.set_row = (os.table.set_row + 1) % 3,
            KeyId::Exit | KeyId::F6 | KeyId::Exe => os.table.view = TableView::Sheet,
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.table.edit.set(tok); os.table.editing = true; },
        }
        return;
    }
    match key {
        KeyId::Up => os.table.scroll = os.table.scroll.saturating_sub(1),
        KeyId::Down => os.table.scroll = (os.table.scroll + 1).min(120),
        KeyId::F5 => { os.table.view = TableView::Set; os.table.editing = false; }
        KeyId::F6 => { os.mode = crate::os::state::ScreenMode::App(AppId::Graph); os.graph.view = crate::os::app_states::GraphView::Plot; }
        _ => {}
    }
}

pub fn render_table(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    if os.table.view == TableView::Set {
        c.draw_text(10, BODY_Y + 6, "Table Setting", CASIO_BLUE_DARK, 1);
        for (i, (k, v)) in [("Start", os.table.start), ("End", os.table.end), ("Step", os.table.step)].iter().enumerate() {
            let (y, sel) = (BODY_Y + 28 + (i as i32) * 28, i == os.table.set_row);
            c.fill_rect(8, y, 368, 24, if sel { CASIO_BLUE } else { ROW_ALT });
            c.draw_text(16, y + 7, k, if sel { WHITE } else { BLACK }, 1);
            let txt = if sel && os.table.editing { format!("{}_", os.table.edit.buf) } else { format_f64(*v, os.setup.display_fmt) };
            c.draw_text_right(366, y + 7, &txt, if sel { SHIFT_YELLOW } else { CASIO_BLUE_DARK }, 1);
        }
        draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::selected("TABL")]);
        return;
    }
    c.fill_rect(0, BODY_Y, 384, 20, CASIO_BLUE_LIGHT);
    c.draw_text(14, BODY_Y + 6, "X", BLACK, 1);
    c.draw_text(108, BODY_Y + 6, "Y1", GRAPH_COLORS[0], 1);
    c.draw_text(204, BODY_Y + 6, "Y2", GRAPH_COLORS[1], 1);
    c.draw_text(300, BODY_Y + 6, "Y3", GRAPH_COLORS[2], 1);
    for r in 0..7 {
        let idx = os.table.scroll + r;
        let x = os.table.start + (idx as f64) * os.table.step;
        if x > os.table.end + 1e-9 { break; }
        let y = BODY_Y + 22 + (r as i32) * 20;
        if r % 2 == 1 { c.fill_rect(0, y, 384, 20, ROW_ALT); }
        c.draw_text_right(88, y + 5, &format_f64(x, os.setup.display_fmt), BLACK, 1);
        for fi in 0..3 {
            let val = if os.ctx.y_funcs[fi].trim().is_empty() { "-".into() }
            else { eval_with_x(&os.ctx.y_funcs[fi], x, &os.ctx).map(|v| format_f64(v, os.setup.display_fmt)).unwrap_or_else(|_| "ERR".into()) };
            c.draw_text_right(184 + (fi as i32) * 96, y + 5, &val, GRAPH_COLORS[fi], 1);
        }
    }
    draw_softkey_bar(c, &[None, None, None, None, SoftKey::action("SET"), SoftKey::action("G-CON")]);
}
