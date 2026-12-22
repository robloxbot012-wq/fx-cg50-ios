use sh7305_core::KeyId;

use crate::math::{
    definite_integral, eval_readonly, eval_with_x, find_extrema, find_intersections, find_roots,
    format_f64, Value,
};
use crate::os::app_states::GraphView;
use crate::os::key_input::key_to_token;
use crate::os::state::{ScreenMode, VWindow};
use crate::os::Cg50Os;

pub(super) fn active_funcs(os: &Cg50Os) -> Vec<usize> {
    (0..6)
        .filter(|&i| os.graph.active[i] && !os.ctx.y_funcs[i].trim().is_empty())
        .collect()
}

pub(super) fn current_func(os: &Cg50Os) -> usize {
    let act = active_funcs(os);
    if act.contains(&os.graph.trace_func) {
        os.graph.trace_func
    } else {
        act.first().copied().unwrap_or(0)
    }
}

pub(super) fn isct_pair(os: &Cg50Os) -> Option<(usize, usize)> {
    let act = active_funcs(os);
    if act.len() < 2 {
        return None;
    }
    let pos = act
        .iter()
        .position(|&i| i == os.graph.trace_func)
        .unwrap_or(0);
    Some((act[pos], act[(pos + 1) % act.len()]))
}

pub fn handle_graph_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    // Authentic Casio SHIFT+F1..F6 Graph Hotkeys (TRACE, ZOOM, V-WIN, SKETCH, G-SLV, G<->T)
    if shift {
        match key {
            KeyId::F1 => {
                enter_trace(os);
                return;
            }
            KeyId::F2 => {
                os.graph.view = GraphView::Zoom;
                return;
            }
            KeyId::F3 => {
                os.graph.view = GraphView::VWin;
                os.graph.vwin_editing = false;
                return;
            }
            KeyId::F4 => {
                os.graph.trace_func = current_func(os);
                os.graph.view = GraphView::Sketch;
                return;
            }
            KeyId::F5 => {
                enter_gsolve(os);
                return;
            }
            KeyId::F6 => {
                if os.graph.view == GraphView::FuncList {
                    enter_plot(os);
                } else {
                    os.graph.editing = false;
                    os.graph.view = GraphView::FuncList;
                }
                return;
            }
            _ => {}
        }
    }

    match os.graph.view {
        GraphView::FuncList => handle_func_list(os, key, shift, alpha),
        GraphView::VWin => handle_vwin(os, key, shift, alpha),
        GraphView::Plot
        | GraphView::Trace
        | GraphView::Zoom
        | GraphView::Sketch
        | GraphView::GSolve
        | GraphView::GSolveRes => handle_plot_keys(os, key),
    }
}

fn enter_plot(os: &mut Cg50Os) {
    os.graph.editing = false;
    os.graph.tangent_x = None;
    os.graph.integral_range = None;
    os.graph.gsolve_pts.clear();
    os.graph.trace_func = current_func(os);
    os.graph.view = GraphView::Plot;
}

fn enter_trace(os: &mut Cg50Os) {
    os.graph.editing = false;
    os.graph.trace_func = current_func(os);
    let w = os.graph.vwin;
    if !(os.graph.trace_x >= w.xmin && os.graph.trace_x <= w.xmax) || os.graph.view != GraphView::Trace {
        os.graph.trace_x = 0.5 * (w.xmin + w.xmax);
    }
    os.graph.view = GraphView::Trace;
}

fn enter_gsolve(os: &mut Cg50Os) {
    os.graph.editing = false;
    os.graph.trace_func = current_func(os);
    os.graph.view = GraphView::GSolve;
}

fn step_active_func(os: &mut Cg50Os, forward: bool) -> bool {
    let act = active_funcs(os);
    if act.len() <= 1 {
        if let Some(&first) = act.first() {
            os.graph.trace_func = first;
        }
        return false;
    }
    let pos = act
        .iter()
        .position(|&i| i == os.graph.trace_func)
        .unwrap_or(0);
    os.graph.trace_func = if forward {
        act[(pos + 1) % act.len()]
    } else {
        act[(pos + act.len() - 1) % act.len()]
    };
    true
}

fn commit_func_edit(os: &mut Cg50Os, advance: bool) {
    let sel = os.graph.selected;
    let trimmed = os.graph.edit.buf.trim().to_string();
    os.ctx.y_funcs[sel] = trimmed;
    os.graph.active[sel] = !os.ctx.y_funcs[sel].is_empty();
    os.graph.editing = false;
    if advance {
        os.graph.selected = (sel + 1) % 6;
    }
}

fn handle_func_list(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.graph.editing {
        match key {
            KeyId::Exit => os.graph.editing = false,
            KeyId::AcOn => {
                if os.graph.edit.buf.is_empty() {
                    os.graph.editing = false;
                } else {
                    os.graph.edit.clear();
                }
            }
            KeyId::Del => os.graph.edit.backspace(),
            KeyId::Left => os.graph.edit.move_left(),
            KeyId::Right => os.graph.edit.move_right(),
            KeyId::F1 => os.graph.edit.insert_str("X"),
            KeyId::F2 => os.graph.edit.insert_str("²"),
            KeyId::F3 => os.graph.edit.insert_str("√("),
            KeyId::F4 => os.graph.edit.clear(),
            KeyId::F6 => commit_func_edit(os, false),
            KeyId::Exe => commit_func_edit(os, true),
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.graph.edit.insert_str(tok);
                }
            }
        }
        return;
    }

    let sel = os.graph.selected;
    match key {
        KeyId::Up => os.graph.selected = (sel + 5) % 6,
        KeyId::Down => os.graph.selected = (sel + 1) % 6,
        KeyId::F1 => {
            if os.ctx.y_funcs[sel].trim().is_empty() {
                os.graph.active[sel] = false;
            } else {
                os.graph.active[sel] = !os.graph.active[sel];
            }
        }
        KeyId::F2 => {
            os.ctx.y_funcs[sel].clear();
            os.graph.active[sel] = false;
        }
        KeyId::F3 => {
            os.graph.view = GraphView::VWin;
            os.graph.vwin_editing = false;
        }
        KeyId::F4 | KeyId::Exe | KeyId::Right => {
            os.graph.edit.set(&os.ctx.y_funcs[sel]);
            os.graph.editing = true;
        }
        KeyId::F5 => {
            os.prev_mode = os.mode;
            os.mode = ScreenMode::Setup;
        }
        KeyId::F6 => enter_plot(os),
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                os.graph.edit.set(tok);
                os.graph.editing = true;
            }
        }
    }
}

fn parse_vwin_value(s: &str, os: &Cg50Os) -> Option<f64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(v) = trimmed.parse::<f64>() {
        if v.is_finite() {
            return Some(v);
        }
    }
    match eval_readonly(trimmed, &os.ctx).ok()? {
        Value::Real(v) if v.is_finite() => Some(v),
        Value::Exact(r) => {
            let v = r.to_f64();
            if v.is_finite() { Some(v) } else { None }
        }
        _ => None,
    }
}

fn vwin_field(w: VWindow, row: usize) -> f64 {
    match row {
        0 => w.xmin,
        1 => w.xmax,
        2 => w.xscale,
        3 => w.ymin,
        4 => w.ymax,
        _ => w.yscale,
    }
}

fn square_vwin(w: &mut VWindow) {
    // Plot canvas is 384 x 168 (aspect ratio = 383 / 167)
    let aspect = 383.0 / 167.0;
    let cy = 0.5 * (w.ymin + w.ymax);
    let cx = 0.5 * (w.xmin + w.xmax);
    let half_y = (0.5 * (w.ymax - w.ymin)).max(1e-3);
    let half_x = half_y * aspect;
    w.xmin = cx - half_x;
    w.xmax = cx + half_x;
    w.ymin = cy - half_y;
    w.ymax = cy + half_y;
}

fn handle_vwin(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    if os.graph.vwin_editing {
        match key {
            KeyId::Exit => os.graph.vwin_editing = false,
            KeyId::Del => os.graph.vwin_edit.backspace(),
            KeyId::AcOn => {
                if os.graph.vwin_edit.buf.is_empty() {
                    os.graph.vwin_editing = false;
                } else {
                    os.graph.vwin_edit.clear();
                }
            }
            KeyId::Left => os.graph.vwin_edit.move_left(),
            KeyId::Right => os.graph.vwin_edit.move_right(),
            KeyId::Exe | KeyId::F6 => {
                if let Some(v) = parse_vwin_value(&os.graph.vwin_edit.buf, os) {
                    match os.graph.vwin_row {
                        0 => os.graph.vwin.xmin = v,
                        1 => os.graph.vwin.xmax = v,
                        2 => os.graph.vwin.xscale = v.abs().max(0.01),
                        3 => os.graph.vwin.ymin = v,
                        4 => os.graph.vwin.ymax = v,
                        _ => os.graph.vwin.yscale = v.abs().max(0.01),
                    }
                    if os.graph.vwin.xmax <= os.graph.vwin.xmin {
                        os.graph.vwin.xmax = os.graph.vwin.xmin + 1.0;
                    }
                    if os.graph.vwin.ymax <= os.graph.vwin.ymin {
                        os.graph.vwin.ymax = os.graph.vwin.ymin + 1.0;
                    }
                }
                os.graph.vwin_editing = false;
                os.graph.vwin_row = (os.graph.vwin_row + 1) % 6;
            }
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.graph.vwin_edit.insert_str(tok);
                }
            }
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
        KeyId::F4 | KeyId::Right => {
            let val = vwin_field(os.graph.vwin, os.graph.vwin_row);
            let s = format_f64(val, os.setup.display_fmt);
            os.graph.vwin_edit.set(&s);
            os.graph.vwin_editing = true;
        }
        KeyId::F5 => square_vwin(&mut os.graph.vwin),
        KeyId::F6 | KeyId::Exe => os.graph.view = GraphView::Plot,
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                os.graph.vwin_edit.set(tok);
                os.graph.vwin_editing = true;
            }
        }
    }
}

fn zoom_by(w: &mut VWindow, f: f64) {
    let (cx, rx) = (0.5 * (w.xmin + w.xmax), (0.5 * (w.xmax - w.xmin) * f).clamp(1e-4, 1e6));
    let (cy, ry) = (0.5 * (w.ymin + w.ymax), (0.5 * (w.ymax - w.ymin) * f).clamp(1e-4, 1e6));
    w.xmin = cx - rx;
    w.xmax = cx + rx;
    w.ymin = cy - ry;
    w.ymax = cy + ry;
}

fn nice_tick_step(span: f64) -> f64 {
    let raw = (span / 6.0).max(1e-4);
    let exp = 10.0_f64.powf(raw.log10().floor());
    let frac = raw / exp;
    let nice = if frac <= 1.5 {
        1.0
    } else if frac <= 3.5 {
        2.0
    } else if frac <= 7.5 {
        5.0
    } else {
        10.0
    };
    (nice * exp).max(0.01)
}

fn auto_fit_y(os: &mut Cg50Os) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for i in active_funcs(os) {
        for k in 0..=120 {
            let x = os.graph.vwin.xmin
                + (k as f64 / 120.0) * (os.graph.vwin.xmax - os.graph.vwin.xmin);
            if let Ok(y) = eval_with_x(&os.ctx.y_funcs[i], x, &os.ctx) {
                if y.is_finite() && y.abs() < 1e5 {
                    lo = lo.min(y);
                    hi = hi.max(y);
                }
            }
        }
    }
    if lo.is_finite() && hi.is_finite() {
        if (hi - lo).abs() < 1e-6 {
            os.graph.vwin.ymin = lo - 2.0;
            os.graph.vwin.ymax = hi + 2.0;
        } else {
            let pad = (hi - lo) * 0.14;
            os.graph.vwin.ymin = lo - pad;
            os.graph.vwin.ymax = hi + pad;
        }
        os.graph.vwin.yscale = nice_tick_step(os.graph.vwin.ymax - os.graph.vwin.ymin);
    }
}

fn clean_zero(v: f64) -> f64 {
    if v.abs() < 1e-10 { 0.0 } else { v }
}

fn find_all_roots(expr: &str, xmin: f64, xmax: f64, ctx: &crate::math::EvalContext) -> Vec<(f64, f64)> {
    let mut pts = find_roots(expr, xmin, xmax, ctx);
    let tol = ((xmax - xmin) / 150.0).max(1e-5);
    // Catch even-multiplicity tangent roots like X^2 or (X-1)^2
    for find_max in [false, true] {
        for (ex, ey) in find_extrema(expr, xmin, xmax, find_max, ctx) {
            if ey.abs() < 1e-5 && !pts.iter().any(|(rx, _)| (*rx - ex).abs() < tol) {
                pts.push((ex, 0.0));
            }
        }
    }
    for p in &mut pts {
        p.0 = clean_zero(p.0);
        p.1 = 0.0;
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    pts
}

fn gsolve_mode_from_label(label: &str) -> Option<usize> {
    match label {
        "ROOT" => Some(0),
        "MAX" => Some(1),
        "MIN" => Some(2),
        "Y-ICPT" => Some(3),
        "ISCT" => Some(4),
        "∫dx" => Some(5),
        _ => None,
    }
}

fn sync_integral_from_idx(os: &mut Cg50Os) {
    let fi = current_func(os);
    if let Some(&(a, b)) = os.graph.gsolve_pts.get(os.graph.gsolve_idx) {
        if let Ok(area) = definite_integral(&os.ctx.y_funcs[fi], a, b, &os.ctx) {
            if area.is_finite() {
                os.graph.integral_range = Some((a, b, clean_zero(area)));
                return;
            }
        }
    }
    os.graph.integral_range = None;
}

fn run_gsolve(os: &mut Cg50Os, label: &str, mode: usize) {
    let active = active_funcs(os);
    let f0 = current_func(os);
    os.graph.trace_func = f0;
    os.graph.gsolve_label = label.into();
    os.graph.gsolve_idx = 0;
    os.graph.integral_range = None;

    if active.is_empty() {
        os.graph.gsolve_pts.clear();
        os.graph.view = GraphView::GSolveRes;
        return;
    }

    let (xmin, xmax) = (os.graph.vwin.xmin, os.graph.vwin.xmax);
    let expr = os.ctx.y_funcs[f0].clone();

    os.graph.gsolve_pts = match mode {
        0 => find_all_roots(&expr, xmin, xmax, &os.ctx),
        1 => {
            let mut pts = find_extrema(&expr, xmin, xmax, true, &os.ctx);
            for p in &mut pts {
                p.0 = clean_zero(p.0);
                p.1 = clean_zero(p.1);
            }
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            pts
        }
        2 => {
            let mut pts = find_extrema(&expr, xmin, xmax, false, &os.ctx);
            for p in &mut pts {
                p.0 = clean_zero(p.0);
                p.1 = clean_zero(p.1);
            }
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            pts
        }
        3 => eval_with_x(&expr, 0.0, &os.ctx)
            .ok()
            .filter(|y| y.is_finite())
            .map(|y| vec![(0.0, clean_zero(y))])
            .unwrap_or_default(),
        4 => {
            if let Some((fa, fb)) = isct_pair(os) {
                let mut pts = find_intersections(
                    &os.ctx.y_funcs[fa],
                    &os.ctx.y_funcs[fb],
                    xmin,
                    xmax,
                    &os.ctx,
                );
                for p in &mut pts {
                    p.0 = clean_zero(p.0);
                    p.1 = clean_zero(p.1);
                }
                pts.sort_by(|a, b| a.0.total_cmp(&b.0));
                pts
            } else {
                Vec::new()
            }
        }
        5 => {
            let roots = find_all_roots(&expr, xmin, xmax, &os.ctx);
            let mut candidates: Vec<(f64, f64)> = Vec::new();
            if roots.len() >= 2 {
                for w in roots.windows(2) {
                    if w[1].0 - w[0].0 > 1e-4 {
                        candidates.push((w[0].0, w[1].0));
                    }
                }
                if roots.len() > 2 && roots[roots.len() - 1].0 - roots[0].0 > 1e-4 {
                    candidates.push((roots[0].0, roots[roots.len() - 1].0));
                }
            }
            let span = (xmax - xmin).max(1e-3);
            let def_a = 0.0f64.clamp(xmin, xmax - span * 0.1);
            let def_b = (def_a + span * 0.25).min(xmax);
            if def_b > def_a + 1e-4 && candidates.is_empty() {
                candidates.push((clean_zero(def_a), clean_zero(def_b)));
                let sym_a = clean_zero(xmin + span * 0.25);
                let sym_b = clean_zero(xmax - span * 0.25);
                if (sym_a - def_a).abs() > 1e-3 || (sym_b - def_b).abs() > 1e-3 {
                    candidates.push((sym_a, sym_b));
                }
            }
            let valid: Vec<(f64, f64)> = candidates
                .into_iter()
                .filter(|&(a, b)| {
                    definite_integral(&expr, a, b, &os.ctx)
                        .map(|v| v.is_finite())
                        .unwrap_or(false)
                })
                .collect();
            if let Some(&(a, b)) = valid.first() {
                if let Ok(area) = definite_integral(&expr, a, b, &os.ctx) {
                    os.graph.integral_range = Some((a, b, clean_zero(area)));
                }
            }
            valid
        }
        _ => Vec::new(),
    };
    os.graph.view = GraphView::GSolveRes;
}

fn pan_vwin(os: &mut Cg50Os, key: KeyId) {
    let dx = (os.graph.vwin.xmax - os.graph.vwin.xmin) * 0.1;
    let dy = (os.graph.vwin.ymax - os.graph.vwin.ymin) * 0.1;
    match key {
        KeyId::Left => {
            os.graph.vwin.xmin -= dx;
            os.graph.vwin.xmax -= dx;
        }
        KeyId::Right => {
            os.graph.vwin.xmin += dx;
            os.graph.vwin.xmax += dx;
        }
        KeyId::Up => {
            os.graph.vwin.ymin += dy;
            os.graph.vwin.ymax += dy;
        }
        KeyId::Down => {
            os.graph.vwin.ymin -= dy;
            os.graph.vwin.ymax -= dy;
        }
        _ => {}
    }
}

fn handle_plot_keys(os: &mut Cg50Os, key: KeyId) {
    let span_x = (os.graph.vwin.xmax - os.graph.vwin.xmin).max(1e-6);
    match os.graph.view {
        GraphView::Zoom => match key {
            KeyId::F1 => square_vwin(&mut os.graph.vwin),
            KeyId::F2 => os.graph.vwin = VWindow::std_win(),
            KeyId::F3 => zoom_by(&mut os.graph.vwin, 0.5),
            KeyId::F4 => zoom_by(&mut os.graph.vwin, 2.0),
            KeyId::F5 => auto_fit_y(os),
            KeyId::F6 => os.graph.vwin = VWindow::init(),
            KeyId::Left | KeyId::Right | KeyId::Up | KeyId::Down => pan_vwin(os, key),
            KeyId::Exit | KeyId::Exe => os.graph.view = GraphView::Plot,
            _ => {}
        },
        GraphView::Sketch => match key {
            KeyId::F1 => {
                os.graph.tangent_x = None;
                os.graph.integral_range = None;
                os.graph.view = GraphView::Plot;
            }
            KeyId::F2 => {
                os.graph.trace_func = current_func(os);
                let w = os.graph.vwin;
                if !(os.graph.trace_x >= w.xmin && os.graph.trace_x <= w.xmax) {
                    os.graph.trace_x = 0.5 * (w.xmin + w.xmax);
                }
                os.graph.tangent_x = Some(os.graph.trace_x);
            }
            KeyId::Left => {
                if let Some(tx) = os.graph.tangent_x {
                    let nx = (tx - span_x / 48.0).max(os.graph.vwin.xmin);
                    os.graph.tangent_x = Some(nx);
                    os.graph.trace_x = nx;
                }
            }
            KeyId::Right => {
                if let Some(tx) = os.graph.tangent_x {
                    let nx = (tx + span_x / 48.0).min(os.graph.vwin.xmax);
                    os.graph.tangent_x = Some(nx);
                    os.graph.trace_x = nx;
                }
            }
            KeyId::Up => {
                step_active_func(os, false);
            }
            KeyId::Down => {
                step_active_func(os, true);
            }
            KeyId::Exit | KeyId::Exe | KeyId::F6 => os.graph.view = GraphView::Plot,
            _ => {}
        },
        GraphView::GSolve => match key {
            KeyId::F1 => run_gsolve(os, "ROOT", 0),
            KeyId::F2 => run_gsolve(os, "MAX", 1),
            KeyId::F3 => run_gsolve(os, "MIN", 2),
            KeyId::F4 => run_gsolve(os, "Y-ICPT", 3),
            KeyId::F5 => run_gsolve(os, "ISCT", 4),
            KeyId::F6 => run_gsolve(os, "∫dx", 5),
            KeyId::Up => {
                step_active_func(os, false);
            }
            KeyId::Down => {
                step_active_func(os, true);
            }
            KeyId::Exit => os.graph.view = GraphView::Plot,
            _ => {}
        },
        GraphView::GSolveRes => match key {
            KeyId::Left if !os.graph.gsolve_pts.is_empty() => {
                let n = os.graph.gsolve_pts.len();
                os.graph.gsolve_idx = (os.graph.gsolve_idx + n - 1) % n;
                if os.graph.gsolve_label == "∫dx" {
                    sync_integral_from_idx(os);
                }
            }
            KeyId::Right if !os.graph.gsolve_pts.is_empty() => {
                let n = os.graph.gsolve_pts.len();
                os.graph.gsolve_idx = (os.graph.gsolve_idx + 1) % n;
                if os.graph.gsolve_label == "∫dx" {
                    sync_integral_from_idx(os);
                }
            }
            KeyId::Up | KeyId::Down => {
                if step_active_func(os, key == KeyId::Down) {
                    let lbl = os.graph.gsolve_label.clone();
                    if let Some(mode) = gsolve_mode_from_label(&lbl) {
                        run_gsolve(os, &lbl, mode);
                    }
                }
            }
            KeyId::F1 => enter_trace(os),
            KeyId::F2 => os.graph.view = GraphView::Zoom,
            KeyId::F3 => {
                os.graph.view = GraphView::VWin;
                os.graph.vwin_editing = false;
            }
            KeyId::F4 => os.graph.view = GraphView::Sketch,
            KeyId::F5 => enter_gsolve(os),
            KeyId::F6 => os.graph.view = GraphView::FuncList,
            KeyId::Exit => {
                os.graph.integral_range = None;
                os.graph.view = GraphView::Plot;
            }
            _ => {}
        },
        GraphView::Trace => match key {
            KeyId::Left => {
                let step = span_x / 96.0;
                os.graph.trace_x -= step;
                if os.graph.trace_x < os.graph.vwin.xmin {
                    os.graph.vwin.xmin -= step;
                    os.graph.vwin.xmax -= step;
                }
            }
            KeyId::Right => {
                let step = span_x / 96.0;
                os.graph.trace_x += step;
                if os.graph.trace_x > os.graph.vwin.xmax {
                    os.graph.vwin.xmin += step;
                    os.graph.vwin.xmax += step;
                }
            }
            KeyId::Up => {
                step_active_func(os, false);
            }
            KeyId::Down => {
                step_active_func(os, true);
            }
            KeyId::F2 => os.graph.view = GraphView::Zoom,
            KeyId::F3 => {
                os.graph.view = GraphView::VWin;
                os.graph.vwin_editing = false;
            }
            KeyId::F4 => os.graph.view = GraphView::Sketch,
            KeyId::F5 => enter_gsolve(os),
            KeyId::F6 => os.graph.view = GraphView::FuncList,
            KeyId::Exit => os.graph.view = GraphView::Plot,
            _ => {}
        },
        _ => match key {
            KeyId::Left | KeyId::Right | KeyId::Up | KeyId::Down => pan_vwin(os, key),
            KeyId::F1 => enter_trace(os),
            KeyId::F2 => os.graph.view = GraphView::Zoom,
            KeyId::F3 => {
                os.graph.view = GraphView::VWin;
                os.graph.vwin_editing = false;
            }
            KeyId::F4 => os.graph.view = GraphView::Sketch,
            KeyId::F5 => enter_gsolve(os),
            KeyId::F6 | KeyId::Exit => os.graph.view = GraphView::FuncList,
            _ => {}
        },
    }
}

#[cfg(test)]
mod tests {
    use sh7305_core::{HostWallClock, KeyId};

    use crate::display::{AngleUnit, AppId, GRAPH_COLORS};
    use crate::os::app_states::GraphView;
    use crate::os::state::ScreenMode;
    use crate::Cg50Os;

    fn tap(os: &mut Cg50Os, key: KeyId) {
        os.set_key(key, true);
        os.set_key(key, false);
        os.step_frame();
    }

    fn open_graph() -> Cg50Os {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key5);
        assert_eq!(os.mode, ScreenMode::App(AppId::Graph));
        assert_eq!(os.graph.view, GraphView::FuncList);
        os
    }

    #[test]
    fn func_list_editing_sel_del_and_setup_navigation() {
        let mut os = open_graph();

        // F1 SEL toggles active flag on Y1
        assert!(os.graph.active[0]);
        tap(&mut os, KeyId::F1);
        assert!(!os.graph.active[0]);
        tap(&mut os, KeyId::F1);
        assert!(os.graph.active[0]);

        // Move to Y3 and type directly: X²-4 with cursor editing
        tap(&mut os, KeyId::Down);
        tap(&mut os, KeyId::Down);
        assert_eq!(os.graph.selected, 2);
        for k in [KeyId::Xot, KeyId::Square, KeyId::Sub, KeyId::Key4, KeyId::Exe] {
            tap(&mut os, k);
        }
        assert_eq!(os.ctx.y_funcs[2], "X²-4");
        assert!(os.graph.active[2]);
        assert!(!os.graph.editing);
        assert_eq!(os.graph.selected, 3);

        // Move back to Y3, press EXE to enter edit, move left, insert '1' before '4' -> X²-14
        tap(&mut os, KeyId::Up);
        tap(&mut os, KeyId::Exe);
        assert!(os.graph.editing);
        tap(&mut os, KeyId::Left);
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::F6);
        assert_eq!(os.ctx.y_funcs[2], "X²-14");

        // F2 DEL clears Y3 and disables active
        tap(&mut os, KeyId::F2);
        assert!(os.ctx.y_funcs[2].is_empty());
        assert!(!os.graph.active[2]);

        // F5 SET opens Setup, EXIT returns to Graph
        tap(&mut os, KeyId::F5);
        assert_eq!(os.mode, ScreenMode::Setup);
        tap(&mut os, KeyId::Exit);
        assert_eq!(os.mode, ScreenMode::App(AppId::Graph));
    }

    #[test]
    fn vwin_presets_expression_parsing_and_zoom() {
        let mut os = open_graph();
        tap(&mut os, KeyId::F3);
        assert_eq!(os.graph.view, GraphView::VWin);

        // STD, TRIG, INIT, SQR
        tap(&mut os, KeyId::F3);
        assert!((os.graph.vwin.xmax - 10.0).abs() < 1e-9);
        os.setup.angle = AngleUnit::Rad;
        tap(&mut os, KeyId::F2);
        assert!((os.graph.vwin.xmax - std::f64::consts::TAU).abs() < 1e-4);
        tap(&mut os, KeyId::F1);
        assert!((os.graph.vwin.xmax - 6.3).abs() < 1e-9);

        // Direct expression edit on Xmin: -2π
        for k in [KeyId::Neg, KeyId::Key2, KeyId::Shift, KeyId::Exp, KeyId::Exe] {
            tap(&mut os, k);
        }
        assert!((os.graph.vwin.xmin + std::f64::consts::TAU).abs() < 1e-6);

        // SQR matches 383:167 plot aspect ratio
        tap(&mut os, KeyId::F5);
        let ratio = (os.graph.vwin.xmax - os.graph.vwin.xmin)
            / (os.graph.vwin.ymax - os.graph.vwin.ymin);
        assert!((ratio - 383.0 / 167.0).abs() < 1e-6);

        // Draw -> Zoom IN / OUT / AUTO / ORIG
        tap(&mut os, KeyId::F6);
        assert_eq!(os.graph.view, GraphView::Plot);
        tap(&mut os, KeyId::F2);
        assert_eq!(os.graph.view, GraphView::Zoom);
        let w0 = os.graph.vwin.xmax - os.graph.vwin.xmin;
        tap(&mut os, KeyId::F3); // IN
        assert!(((os.graph.vwin.xmax - os.graph.vwin.xmin) - w0 * 0.5).abs() < 1e-6);
        tap(&mut os, KeyId::F4); // OUT
        assert!(((os.graph.vwin.xmax - os.graph.vwin.xmin) - w0).abs() < 1e-6);
        tap(&mut os, KeyId::F6); // ORIG
        assert!((os.graph.vwin.xmax - 6.3).abs() < 1e-9);
    }

    #[test]
    fn trace_and_gsolve_all_modes_cycle_and_shade() {
        let mut os = open_graph();
        tap(&mut os, KeyId::F6); // DRAW
        assert_eq!(os.graph.view, GraphView::Plot);

        // Trace: step right and switch curves
        tap(&mut os, KeyId::F1);
        assert_eq!(os.graph.view, GraphView::Trace);
        let x0 = os.graph.trace_x;
        tap(&mut os, KeyId::Right);
        assert!(os.graph.trace_x > x0);
        assert_eq!(os.graph.trace_func, 0);
        tap(&mut os, KeyId::Down);
        assert_eq!(os.graph.trace_func, 1);
        tap(&mut os, KeyId::Up);
        assert_eq!(os.graph.trace_func, 0);

        // G-Solve ROOT on Y1 = 0.3X^3 - X -> 3 roots, Left/Right cycles
        tap(&mut os, KeyId::Shift);
        tap(&mut os, KeyId::F5);
        tap(&mut os, KeyId::F1);
        assert_eq!(os.graph.view, GraphView::GSolveRes);
        assert_eq!(os.graph.gsolve_pts.len(), 3);
        assert_eq!(os.graph.gsolve_idx, 0);
        tap(&mut os, KeyId::Right);
        assert_eq!(os.graph.gsolve_idx, 1);
        assert!(os.graph.gsolve_pts[1].0.abs() < 1e-6);
        tap(&mut os, KeyId::Left);
        assert_eq!(os.graph.gsolve_idx, 0);

        // G-Solve MAX / MIN / Y-ICPT / ISCT
        tap(&mut os, KeyId::F5);
        tap(&mut os, KeyId::F2); // MAX
        assert_eq!(os.graph.gsolve_pts.len(), 1);
        assert!((os.graph.gsolve_pts[0].0 + (1.0_f64 / 0.9).sqrt()).abs() < 1e-3);

        tap(&mut os, KeyId::F5);
        tap(&mut os, KeyId::F3); // MIN
        assert_eq!(os.graph.gsolve_pts.len(), 1);
        assert!((os.graph.gsolve_pts[0].0 - (1.0_f64 / 0.9).sqrt()).abs() < 1e-3);

        tap(&mut os, KeyId::F5);
        tap(&mut os, KeyId::F4); // Y-ICPT
        assert_eq!(os.graph.gsolve_pts.len(), 1);
        assert!(os.graph.gsolve_pts[0].1.abs() < 1e-9);

        tap(&mut os, KeyId::F5);
        tap(&mut os, KeyId::F5); // ISCT of Y1 and Y2 -> 3 intersections
        assert_eq!(os.graph.gsolve_pts.len(), 3);

        // G-Solve Integral ∫dx -> shades area and cycles intervals with Right
        tap(&mut os, KeyId::F5);
        tap(&mut os, KeyId::F6);
        let (a0, b0, area0) = os.graph.integral_range.expect("integral range");
        assert!(a0 < b0);
        assert!((area0 - (5.0 / 6.0)).abs() < 1e-3);
        tap(&mut os, KeyId::Right);
        let (_, _, area1) = os.graph.integral_range.expect("second integral lobe");
        assert!((area1 + (5.0 / 6.0)).abs() < 1e-3);
    }

    #[test]
    fn asymptote_does_not_draw_vertical_glitch_line() {
        let mut os = open_graph();
        os.ctx.y_funcs[0] = "1÷X".into();
        os.graph.active = [true, false, false, false, false, false];
        os.setup.axes = false;
        os.setup.grid = false;
        tap(&mut os, KeyId::F6);

        // At center column x = 192 (near X = 0), vertical asymptote must NOT fill the column with Y1 blue
        let blue = GRAPH_COLORS[0];
        let fb = os.framebuffer_rgba();
        let mut blue_hits = 0usize;
        for y in 40..176 {
            let off = (y * 384 + 192) * 4;
            if fb[off] == blue[0] && fb[off + 1] == blue[1] && fb[off + 2] == blue[2] {
                blue_hits += 1;
            }
        }
        assert!(blue_hits < 12, "asymptote drew vertical glitch ({blue_hits} pixels)");
    }
}
