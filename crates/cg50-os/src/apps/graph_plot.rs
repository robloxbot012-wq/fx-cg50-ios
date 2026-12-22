use crate::display::*;
use crate::math::{eval_with_x, format_f64};
use crate::os::app_states::GraphView;
use crate::os::Cg50Os;

pub fn render_graph(os: &Cg50Os, c: &mut Canvas) {
    match os.graph.view {
        GraphView::FuncList => render_func_list(os, c),
        GraphView::VWin => render_vwin(os, c),
        _ => render_plot(os, c),
    }
}

fn render_func_list(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, "Graph Func :Y=", BLACK, 1);
    for i in 0..6 {
        let (y, sel) = (BODY_Y + 23 + (i as i32) * 24, i == os.graph.selected);
        c.fill_rect(6, y, 372, 22, if sel { CASIO_BLUE_LIGHT } else { WHITE });
        c.fill_rect(6, y + 22, 372, 1, GRID_LIGHT);
        if sel { c.stroke_rect(6, y, 372, 22, CASIO_BLUE); }
        c.fill_rect(10, y + 10, 10, 2, GRAPH_COLORS[i]);
        c.draw_text(24, y + 7, &format!("Y{}", i + 1), GRAPH_COLORS[i], 1);
        c.fill_rect(42, y + 4, 14, 14, if os.graph.active[i] { GRAPH_COLORS[i] } else { WHITE });
        c.stroke_rect(42, y + 4, 14, 14, if os.graph.active[i] { GRAPH_COLORS[i] } else { CARD_BORDER });
        c.draw_text(46, y + 7, "=", if os.graph.active[i] { WHITE } else { INK_MUTED }, 1);
        let txt = if sel && os.graph.editing { format!("{}_", os.graph.edit.buf) } else { os.ctx.y_funcs[i].clone() };
        c.draw_text(62, y + 7, &txt, BLACK, 1);
    }
    draw_softkey_bar(c, &[SoftKey::action("SEL"), SoftKey::action("DEL"), SoftKey::action("V-WIN"), SoftKey::action("EDIT"), None, SoftKey::selected("DRAW")]);
}

fn render_vwin(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, "View Window", BLACK, 1);
    let w = os.graph.vwin;
    let rows = [("Xmin", w.xmin), ("Xmax", w.xmax), ("scale", w.xscale), ("Ymin", w.ymin), ("Ymax", w.ymax), ("scale", w.yscale)];
    for (i, (lbl, val)) in rows.iter().enumerate() {
        let (y, sel) = (BODY_Y + 24 + (i as i32) * 23, i == os.graph.vwin_row);
        c.fill_rect(8, y, 368, 21, if sel { CASIO_BLUE_DARK } else if i % 2 == 1 { ROW_ALT } else { WHITE });
        c.fill_rect(8, y + 21, 368, 1, GRID_LIGHT);
        c.draw_text(16, y + 6, lbl, if sel { WHITE } else { BLACK }, 1);
        let txt = if sel && os.graph.vwin_editing { format!("{}_", os.graph.vwin_edit.buf) } else { format_f64(*val, os.setup.display_fmt) };
        c.draw_text(110, y + 6, ":", if sel { WHITE } else { INK_MUTED }, 1);
        c.draw_text_right(368, y + 6, &txt, if sel { SHIFT_YELLOW } else { BLACK }, 1);
    }
    draw_softkey_bar(c, &[SoftKey::action("INIT"), SoftKey::action("TRIG"), SoftKey::action("STD"), None, None, SoftKey::selected("DRAW")]);
}

fn render_plot(os: &Cg50Os, c: &mut Canvas) {
    let (px0, py0, pw, ph) = (0, BODY_Y, 384, BODY_H);
    let clip = ClipRect { x0: px0, y0: py0, x1: px0 + pw, y1: py0 + ph };
    c.fill_rect(px0, py0, pw, ph, WHITE);
    let w = os.graph.vwin;
    let map_x = |x: f64| -> i32 { px0 + (((x - w.xmin) / (w.xmax - w.xmin)) * (pw as f64)) as i32 };
    let map_y = |y: f64| -> i32 { py0 + ph - 1 - (((y - w.ymin) / (w.ymax - w.ymin)) * (ph as f64)) as i32 };

    if os.setup.grid {
        if w.xscale > 0.0 {
            let (mut gx, mut n) = ((w.xmin / w.xscale).ceil() * w.xscale, 0);
            while gx <= w.xmax && n < 64 { c.fill_rect(map_x(gx), py0, 1, ph, GRID_LIGHT); gx += w.xscale; n += 1; }
        }
        if w.yscale > 0.0 {
            let (mut gy, mut n) = ((w.ymin / w.yscale).ceil() * w.yscale, 0);
            while gy <= w.ymax && n < 64 { c.fill_rect(px0, map_y(gy), pw, 1, GRID_LIGHT); gy += w.yscale; n += 1; }
        }
    }
    if os.setup.axes {
        let (ox, oy) = (map_x(0.0), map_y(0.0));
        if oy >= py0 && oy < py0 + ph { c.fill_rect(px0, oy, pw, 1, AXIS_GRAY); }
        if ox >= px0 && ox < px0 + pw { c.fill_rect(ox, py0, 1, ph, AXIS_GRAY); }
    }
    if let Some((a, b, _)) = os.graph.integral_range {
        let (fi, oy) = (os.graph.trace_func, map_y(0.0).clamp(py0, py0 + ph - 1));
        for sx in map_x(a).max(0)..=map_x(b).min(383) {
            let x = w.xmin + (sx as f64 / pw as f64) * (w.xmax - w.xmin);
            if let Ok(y) = eval_with_x(&os.ctx.y_funcs[fi], x, &os.ctx) {
                if y.is_finite() {
                    let sy = map_y(y).clamp(py0, py0 + ph - 1);
                    c.fill_rect(sx, sy.min(oy), 1, (sy - oy).abs() + 1, [196, 224, 255, 255]);
                }
            }
        }
    }
    for i in 0..6 {
        if !os.graph.active[i] || os.ctx.y_funcs[i].trim().is_empty() { continue; }
        let mut prev: Option<(i32, i32)> = None;
        for sx in 0..pw {
            let x = w.xmin + ((sx as f64) / (pw as f64)) * (w.xmax - w.xmin);
            if let Ok(y) = eval_with_x(&os.ctx.y_funcs[i], x, &os.ctx) {
                if y.is_finite() && y.abs() < 1e6 {
                    let sy = map_y(y);
                    if let Some((lx, ly)) = prev { if (sy - ly).abs() < ph { c.draw_line_clipped(lx, ly, sx, sy, GRAPH_COLORS[i], clip); } }
                    prev = Some((sx, sy));
                } else { prev = None; }
            } else { prev = None; }
        }
    }
    render_plot_overlays(os, c, map_x, map_y, clip);
}

fn render_plot_overlays<FX: Fn(f64) -> i32, FY: Fn(f64) -> i32>(os: &Cg50Os, c: &mut Canvas, map_x: FX, map_y: FY, clip: ClipRect) {
    if let Some(tx) = os.graph.tangent_x {
        let fi = os.graph.trace_func;
        if let (Ok(y0), Ok(y1), Ok(y2)) = (eval_with_x(&os.ctx.y_funcs[fi], tx, &os.ctx), eval_with_x(&os.ctx.y_funcs[fi], tx + 1e-4, &os.ctx), eval_with_x(&os.ctx.y_funcs[fi], tx - 1e-4, &os.ctx)) {
            let m = (y1 - y2) / 2e-4;
            let (xa, xb) = (os.graph.vwin.xmin, os.graph.vwin.xmax);
            c.draw_line_clipped(map_x(xa), map_y(y0 + m * (xa - tx)), map_x(xb), map_y(y0 + m * (xb - tx)), CASIO_ORANGE, clip);
        }
    }
    let mut hud: Option<String> = None;
    if os.graph.view == GraphView::Trace {
        let fi = os.graph.trace_func;
        if let Ok(ty) = eval_with_x(&os.ctx.y_funcs[fi], os.graph.trace_x, &os.ctx) {
            let (cx, cy) = (map_x(os.graph.trace_x), map_y(ty));
            c.draw_line_clipped(cx - 5, cy, cx + 5, cy, CASIO_RED, clip);
            c.draw_line_clipped(cx, cy - 5, cx, cy + 5, CASIO_RED, clip);
            hud = Some(format!("Y{} X={} Y={}", fi + 1, format_f64(os.graph.trace_x, os.setup.display_fmt), format_f64(ty, os.setup.display_fmt)));
        }
    } else if os.graph.view == GraphView::GSolveRes {
        if let Some((a, b, area)) = os.graph.integral_range {
            hud = Some(format!("∫[{},{}] = {}", format_f64(a, os.setup.display_fmt), format_f64(b, os.setup.display_fmt), format_f64(area, os.setup.display_fmt)));
        } else if let Some(&(gx, gy)) = os.graph.gsolve_pts.get(os.graph.gsolve_idx) {
            let (cx, cy) = (map_x(gx), map_y(gy));
            c.fill_circle(cx, cy, 3, CASIO_RED);
            hud = Some(format!("{} X={} Y={}", os.graph.gsolve_label, format_f64(gx, os.setup.display_fmt), format_f64(gy, os.setup.display_fmt)));
        } else {
            hud = Some(format!("{}: Not Found", os.graph.gsolve_label));
        }
    }
    if let Some(msg) = hud {
        if os.setup.coord {
            c.fill_rect(0, SOFTKEY_Y - 16, 384, 16, [255, 255, 255, 235]);
            c.fill_rect(0, SOFTKEY_Y - 16, 384, 1, CARD_BORDER);
            c.draw_text(6, SOFTKEY_Y - 13, &msg, CASIO_BLUE_DARK, 1);
        }
    }
    let sk = match os.graph.view {
        GraphView::Zoom => [None, None, SoftKey::action("IN"), SoftKey::action("OUT"), SoftKey::action("AUTO"), SoftKey::action("ORIG")],
        GraphView::Sketch => [SoftKey::action("Cls"), SoftKey::action("Tang"), None, None, None, None],
        GraphView::GSolve => [SoftKey::action("ROOT"), SoftKey::action("MAX"), SoftKey::action("MIN"), SoftKey::action("Y-ICPT"), SoftKey::action("ISCT"), SoftKey::action("∫dx")],
        _ => [SoftKey::action("TRACE"), SoftKey::folder("ZOOM"), SoftKey::action("V-WIN"), SoftKey::folder("SKTCH"), SoftKey::folder("G-SLV"), SoftKey::action("G↔T")],
    };
    draw_softkey_bar(c, &sk);
}
