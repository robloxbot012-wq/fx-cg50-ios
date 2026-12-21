use sh7305_core::KeyId;
use crate::math::{definite_integral, eval_with_x, find_extrema, find_intersections, find_roots};
use crate::os::app_states::GraphView;
use crate::os::key_input::key_to_token;
use crate::os::state::VWindow;
use crate::os::Cg50Os;

pub fn handle_graph_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    // Authentic Casio SHIFT+F1..F6 Graph Hotkeys (TRACE, ZOOM, V-WIN, SKETCH, G-SLV, G<->T)
    if shift {
        match key {
            KeyId::F1 => { enter_trace(os); return; }
            KeyId::F2 => { os.graph.view = GraphView::Zoom; return; }
            KeyId::F3 => { os.graph.view = GraphView::VWin; os.graph.vwin_editing = false; return; }
            KeyId::F4 => { os.graph.view = GraphView::Sketch; return; }
            KeyId::F5 => { os.graph.view = GraphView::GSolve; return; }
            KeyId::F6 => {
                os.graph.view = if os.graph.view == GraphView::FuncList { GraphView::Plot } else { GraphView::FuncList };
                return;
            }
            _ => {}
        }
    }
    match os.graph.view {
        GraphView::FuncList => handle_func_list(os, key, shift, alpha),
        GraphView::VWin => handle_vwin(os, key, shift, alpha),
        GraphView::Plot | GraphView::Trace | GraphView::Zoom | GraphView::Sketch | GraphView::GSolve | GraphView::GSolveRes => {
            handle_plot_keys(os, key);
        }
    }
}

fn enter_trace(os: &mut Cg50Os) {
    os.graph.trace_func = (0..6).find(|&i| os.graph.active[i] && !os.ctx.y_funcs[i].trim().is_empty()).unwrap_or(0);
    os.graph.trace_x = 0.5 * (os.graph.vwin.xmin + os.graph.vwin.xmax);
    os.graph.view = GraphView::Trace;
}

fn handle_func_list(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.graph.editing {
        match key {
            KeyId::Exit => os.graph.editing = false,
            KeyId::AcOn => os.graph.edit.clear(),
            KeyId::Del => os.graph.edit.backspace(),
            KeyId::Left => os.graph.edit.move_left(),
            KeyId::Right => os.graph.edit.move_right(),
            KeyId::Exe => {
                os.ctx.y_funcs[os.graph.selected] = os.graph.edit.buf.trim().to_string();
                os.graph.active[os.graph.selected] = !os.ctx.y_funcs[os.graph.selected].is_empty();
                os.graph.editing = false;
            }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.graph.edit.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::Up => os.graph.selected = (os.graph.selected + 5) % 6,
        KeyId::Down => os.graph.selected = (os.graph.selected + 1) % 6,
        KeyId::F1 => os.graph.active[os.graph.selected] = !os.graph.active[os.graph.selected],
        KeyId::F2 => { os.ctx.y_funcs[os.graph.selected].clear(); os.graph.active[os.graph.selected] = false; }
        KeyId::F3 => { os.graph.view = GraphView::VWin; os.graph.vwin_editing = false; }
        KeyId::F4 => { os.graph.edit.set(&os.ctx.y_funcs[os.graph.selected]); os.graph.editing = true; }
        KeyId::F6 | KeyId::Exe => { os.graph.tangent_x = None; os.graph.integral_range = None; os.graph.view = GraphView::Plot; }
        _ => if let Some(tok) = key_to_token(key, shift, alpha) {
            os.graph.edit.set(tok); os.graph.editing = true;
        },
    }
}

fn handle_vwin(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.graph.vwin_editing {
        match key {
            KeyId::Exit => os.graph.vwin_editing = false,
            KeyId::Del => os.graph.vwin_edit.backspace(),
            KeyId::AcOn => os.graph.vwin_edit.clear(),
            KeyId::Exe => {
                if let Ok(v) = os.graph.vwin_edit.buf.trim().parse::<f64>() {
                    match os.graph.vwin_row {
                        0 => os.graph.vwin.xmin = v, 1 => os.graph.vwin.xmax = v, 2 => os.graph.vwin.xscale = v.abs().max(0.01),
                        3 => os.graph.vwin.ymin = v, 4 => os.graph.vwin.ymax = v, _ => os.graph.vwin.yscale = v.abs().max(0.01),
                    }
                    if os.graph.vwin.xmax <= os.graph.vwin.xmin { os.graph.vwin.xmax = os.graph.vwin.xmin + 1.0; }
                    if os.graph.vwin.ymax <= os.graph.vwin.ymin { os.graph.vwin.ymax = os.graph.vwin.ymin + 1.0; }
                }
                os.graph.vwin_editing = false; os.graph.vwin_row = (os.graph.vwin_row + 1) % 6;
            }
            _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.graph.vwin_edit.insert_str(tok); },
        }
        return;
    }
    match key {
        KeyId::Up => os.graph.vwin_row = (os.graph.vwin_row + 5) % 6,
        KeyId::Down => os.graph.vwin_row = (os.graph.vwin_row + 1) % 6,
        KeyId::Exit => os.graph.view = GraphView::FuncList,
        KeyId::F1 => os.graph.vwin = VWindow::init(),
        KeyId::F2 => os.graph.vwin = VWindow::trig(os.setup.angle),
        KeyId::F3 => os.graph.vwin = VWindow::std_win(),
        KeyId::F6 | KeyId::Exe => os.graph.view = GraphView::Plot,
        _ => if let Some(tok) = key_to_token(key, shift, alpha) { os.graph.vwin_edit.set(tok); os.graph.vwin_editing = true; },
    }
}

fn zoom_by(w: &mut VWindow, f: f64) {
    let (cx, rx) = (0.5 * (w.xmin + w.xmax), 0.5 * (w.xmax - w.xmin) * f);
    let (cy, ry) = (0.5 * (w.ymin + w.ymax), 0.5 * (w.ymax - w.ymin) * f);
    w.xmin = cx - rx; w.xmax = cx + rx; w.ymin = cy - ry; w.ymax = cy + ry;
}

fn auto_fit_y(os: &mut Cg50Os) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for i in 0..6 {
        if !os.graph.active[i] || os.ctx.y_funcs[i].trim().is_empty() { continue; }
        for k in 0..=80 {
            let x = os.graph.vwin.xmin + (k as f64 / 80.0) * (os.graph.vwin.xmax - os.graph.vwin.xmin);
            if let Ok(y) = eval_with_x(&os.ctx.y_funcs[i], x, &os.ctx) {
                if y.is_finite() && y.abs() < 1e5 { lo = lo.min(y); hi = hi.max(y); }
            }
        }
    }
    if lo < hi {
        let pad = (hi - lo) * 0.12;
        os.graph.vwin.ymin = lo - pad; os.graph.vwin.ymax = hi + pad;
    }
}

fn run_gsolve(os: &mut Cg50Os, label: &str, mode: usize) {
    let active: Vec<usize> = (0..6).filter(|&i| os.graph.active[i] && !os.ctx.y_funcs[i].trim().is_empty()).collect();
    let f0 = active.first().copied().unwrap_or(0);
    os.graph.trace_func = f0;
    os.graph.gsolve_label = label.into();
    os.graph.gsolve_idx = 0;
    os.graph.integral_range = None;
    let (xmin, xmax) = (os.graph.vwin.xmin, os.graph.vwin.xmax);
    os.graph.gsolve_pts = match mode {
        0 => find_roots(&os.ctx.y_funcs[f0], xmin, xmax, &os.ctx),
        1 => find_extrema(&os.ctx.y_funcs[f0], xmin, xmax, true, &os.ctx),
        2 => find_extrema(&os.ctx.y_funcs[f0], xmin, xmax, false, &os.ctx),
        3 => eval_with_x(&os.ctx.y_funcs[f0], 0.0, &os.ctx).ok().map(|y| vec![(0.0, y)]).unwrap_or_default(),
        4 if active.len() >= 2 => find_intersections(&os.ctx.y_funcs[active[0]], &os.ctx.y_funcs[active[1]], xmin, xmax, &os.ctx),
        5 => {
            let (a, b) = (0.0f64.max(xmin), (xmax * 0.5).max(xmin + 0.5).min(xmax));
            if let Ok(area) = definite_integral(&os.ctx.y_funcs[f0], a, b, &os.ctx) {
                os.graph.integral_range = Some((a, b, area));
                vec![(b, area)]
            } else { Vec::new() }
        }
        _ => Vec::new(),
    };
    os.graph.view = GraphView::GSolveRes;
}

fn handle_plot_keys(os: &mut Cg50Os, key: KeyId) {
    let dx = (os.graph.vwin.xmax - os.graph.vwin.xmin) * 0.1;
    let dy = (os.graph.vwin.ymax - os.graph.vwin.ymin) * 0.1;
    match os.graph.view {
        GraphView::Zoom => match key {
            KeyId::F3 => zoom_by(&mut os.graph.vwin, 0.5), KeyId::F4 => zoom_by(&mut os.graph.vwin, 2.0),
            KeyId::F5 => auto_fit_y(os), KeyId::F6 => os.graph.vwin = VWindow::init(),
            KeyId::Exit => os.graph.view = GraphView::Plot, _ => {}
        },
        GraphView::Sketch => match key {
            KeyId::F1 => { os.graph.tangent_x = None; os.graph.integral_range = None; os.graph.view = GraphView::Plot; }
            KeyId::F2 => { os.graph.tangent_x = Some(os.graph.trace_x); os.graph.view = GraphView::Plot; }
            KeyId::Exit => os.graph.view = GraphView::Plot, _ => {}
        },
        GraphView::GSolve => match key {
            KeyId::F1 => run_gsolve(os, "ROOT", 0), KeyId::F2 => run_gsolve(os, "MAX", 1),
            KeyId::F3 => run_gsolve(os, "MIN", 2), KeyId::F4 => run_gsolve(os, "Y-ICPT", 3),
            KeyId::F5 => run_gsolve(os, "ISCT", 4), KeyId::F6 => run_gsolve(os, "∫dx", 5),
            KeyId::Exit => os.graph.view = GraphView::Plot, _ => {}
        },
        GraphView::GSolveRes => match key {
            KeyId::Left if !os.graph.gsolve_pts.is_empty() => os.graph.gsolve_idx = (os.graph.gsolve_idx + os.graph.gsolve_pts.len() - 1) % os.graph.gsolve_pts.len(),
            KeyId::Right if !os.graph.gsolve_pts.is_empty() => os.graph.gsolve_idx = (os.graph.gsolve_idx + 1) % os.graph.gsolve_pts.len(),
            KeyId::Exit => os.graph.view = GraphView::Plot, _ => {}
        },
        GraphView::Trace => match key {
            KeyId::Left => os.graph.trace_x = (os.graph.trace_x - dx * 0.25).max(os.graph.vwin.xmin),
            KeyId::Right => os.graph.trace_x = (os.graph.trace_x + dx * 0.25).min(os.graph.vwin.xmax),
            KeyId::Up | KeyId::Down => {
                let act: Vec<usize> = (0..6).filter(|&i| os.graph.active[i] && !os.ctx.y_funcs[i].trim().is_empty()).collect();
                if let Some(p) = act.iter().position(|&i| i == os.graph.trace_func) { os.graph.trace_func = act[(p + 1) % act.len()]; }
            }
            KeyId::Exit => os.graph.view = GraphView::Plot, _ => {}
        },
        _ => match key {
            KeyId::Left => { os.graph.vwin.xmin -= dx; os.graph.vwin.xmax -= dx; }
            KeyId::Right => { os.graph.vwin.xmin += dx; os.graph.vwin.xmax += dx; }
            KeyId::Up => { os.graph.vwin.ymin += dy; os.graph.vwin.ymax += dy; }
            KeyId::Down => { os.graph.vwin.ymin -= dy; os.graph.vwin.ymax -= dy; }
            KeyId::F1 => enter_trace(os), KeyId::F2 => os.graph.view = GraphView::Zoom,
            KeyId::F3 => { os.graph.view = GraphView::VWin; os.graph.vwin_editing = false; }
            KeyId::F4 => os.graph.view = GraphView::Sketch, KeyId::F5 => os.graph.view = GraphView::GSolve,
            KeyId::F6 | KeyId::Exit => os.graph.view = GraphView::FuncList, _ => {}
        },
    }
}
