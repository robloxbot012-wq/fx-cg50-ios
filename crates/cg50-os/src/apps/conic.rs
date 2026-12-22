use sh7305_core::KeyId;

use crate::display::*;
use crate::math::{eval_readonly, exact_real_math, format_f64, DisplayFormat, EvalContext, Value};
use crate::os::extra_states::ConicView;
use crate::os::key_input::key_to_token;
use crate::os::Cg50Os;

const CONIC_TYPES: [&str; 4] = ["Parabola", "Circle", "Ellipse", "Hyperbola"];
const CONIC_FORMULAS_LIN: [&str; 4] = [
    "Y=A(X-H)²+K",
    "(X-H)²+(Y-K)²=R²",
    "(X-H)²/A²+(Y-K)²/B²=1",
    "(X-H)²/A²-(Y-K)²/B²=1",
];
const CONIC_FORMULAS_MATH: [&str; 4] = [
    "Y=A(X-H)²+K",
    "(X-H)²+(Y-K)²=R²",
    "⟦(X-H)²⟨A²⟧+⟦(Y-K)²⟨B²⟧=1",
    "⟦(X-H)²⟨A²⟧-⟦(Y-K)²⟨B²⟧=1",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GSolveMode {
    None,
    Foci,
    Vtx,
    Ctr,
    Ecc,
}

impl GSolveMode {
    fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Foci => 1,
            Self::Vtx => 2,
            Self::Ctr => 3,
            Self::Ecc => 4,
        }
    }

    fn from_code(c: u8) -> Self {
        match c {
            1 => Self::Foci,
            2 => Self::Vtx,
            3 => Self::Ctr,
            4 => Self::Ecc,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PlotState {
    gsolve: GSolveMode,
    pt_idx: usize,
    pan_x: f64,
    pan_y: f64,
    zoom: f64,
}

impl Default for PlotState {
    fn default() -> Self {
        Self { gsolve: GSolveMode::None, pt_idx: 0, pan_x: 0.0, pan_y: 0.0, zoom: 1.0 }
    }
}

impl PlotState {
    fn decode(buf: &str) -> Self {
        let Some(rest) = buf.strip_prefix("P:") else { return Self::default(); };
        let mut it = rest.split(':');
        let gsolve = it.next().and_then(|s| s.parse::<u8>().ok()).map(GSolveMode::from_code).unwrap_or(GSolveMode::None);
        let pt_idx = it.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        let pan_x = it.next().and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0);
        let pan_y = it.next().and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0);
        let zoom = it.next().and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.15, 12.0);
        Self { gsolve, pt_idx, pan_x, pan_y, zoom }
    }

    fn encode(self) -> String {
        format!("P:{}:{}:{:.5}:{:.5}:{:.5}", self.gsolve.code(), self.pt_idx, self.pan_x, self.pan_y, self.zoom)
    }
}

fn default_params_for(kind: usize) -> [f64; 4] {
    match kind {
        0 => [0.5, 2.0, 0.0, 0.0], // Parabola: Y = 0.5 X^2
        1 => [3.0, 3.0, 0.0, 0.0], // Circle: X^2 + Y^2 = 3^2
        2 => [3.0, 2.0, 0.0, 0.0], // Ellipse: X^2/3^2 + Y^2/2^2 = 1
        _ => [2.0, 1.5, 0.0, 0.0], // Hyperbola: X^2/2^2 - Y^2/1.5^2 = 1
    }
}

/// Active parameter rows for each conic type: `(params_index, symbol, description)`.
fn active_param_rows(kind: usize) -> &'static [(usize, &'static str, &'static str)] {
    match kind {
        0 => &[(0, "A", "Opening"), (2, "H", "Vertex X"), (3, "K", "Vertex Y")],
        1 => &[(0, "R", "Radius"), (2, "H", "Center X"), (3, "K", "Center Y")],
        2 => &[(0, "A", "Semi-X"), (1, "B", "Semi-Y"), (2, "H", "Center X"), (3, "K", "Center Y")],
        _ => &[(0, "A", "Transv X"), (1, "B", "Conjug Y"), (2, "H", "Center X"), (3, "K", "Center Y")],
    }
}

fn safe_params(kind: usize, p: [f64; 4]) -> (f64, f64, f64, f64) {
    let h = if p[2].is_finite() { p[2] } else { 0.0 };
    let k = if p[3].is_finite() { p[3] } else { 0.0 };
    match kind {
        0 => {
            let a = if p[0].is_finite() && p[0].abs() >= 1e-6 { p[0] } else { 0.5 };
            (a, 1.0, h, k)
        }
        1 => {
            let r = if p[0].is_finite() && p[0].abs() >= 1e-6 { p[0].abs() } else { 3.0 };
            (r, r, h, k)
        }
        _ => {
            let a = if p[0].is_finite() && p[0].abs() >= 1e-6 { p[0].abs() } else { 2.0 };
            let b = if p[1].is_finite() && p[1].abs() >= 1e-6 { p[1].abs() } else { 1.5 };
            (a, b, h, k)
        }
    }
}

fn conic_foci(kind: usize, params: [f64; 4]) -> Vec<(f64, f64)> {
    let (a, b, h, k) = safe_params(kind, params);
    match kind {
        0 => vec![(h, k + 1.0 / (4.0 * a))],
        1 => vec![(h, k)],
        2 => {
            if (a - b).abs() < 1e-9 {
                vec![(h, k)]
            } else if a > b {
                let c = (a * a - b * b).sqrt();
                vec![(h - c, k), (h + c, k)]
            } else {
                let c = (b * b - a * a).sqrt();
                vec![(h, k - c), (h, k + c)]
            }
        }
        _ => {
            let c = a.hypot(b);
            vec![(h - c, k), (h + c, k)]
        }
    }
}

fn conic_vertices(kind: usize, params: [f64; 4]) -> Vec<(f64, f64)> {
    let (a, b, h, k) = safe_params(kind, params);
    match kind {
        0 => vec![(h, k)],
        1 => vec![(h + a, k), (h - a, k), (h, k + a), (h, k - a)],
        2 => {
            if a >= b {
                vec![(h - a, k), (h + a, k), (h, k + b), (h, k - b)]
            } else {
                vec![(h, k - b), (h, k + b), (h - a, k), (h + a, k)]
            }
        }
        _ => vec![(h - a, k), (h + a, k)],
    }
}

fn conic_eccentricity(kind: usize, params: [f64; 4]) -> f64 {
    let (a, b, _, _) = safe_params(kind, params);
    match kind {
        0 => 1.0,
        1 => 0.0,
        2 => {
            let major = a.max(b);
            let minor = a.min(b);
            ((major * major - minor * minor).max(0.0)).sqrt() / major
        }
        _ => a.hypot(b) / a,
    }
}

fn parse_param_value(raw: &str, ctx: &EvalContext) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = trimmed.replace('−', "-");
    if let Ok(v) = normalized.parse::<f64>() {
        if v.is_finite() {
            return Some(v);
        }
    }
    // Auto-close unmatched parentheses for expressions like `√(2`
    let mut expr = normalized;
    let opens = expr.chars().filter(|&ch| ch == '(').count();
    let closes = expr.chars().filter(|&ch| ch == ')').count();
    for _ in closes..opens {
        expr.push(')');
    }
    match eval_readonly(&expr, ctx).ok()? {
        Value::Real(v) if v.is_finite() => Some(v),
        Value::Exact(r) => {
            let v = r.to_f64();
            if v.is_finite() { Some(v) } else { None }
        }
        Value::Complex(re, im) if im.abs() < 1e-12 && re.is_finite() => Some(re),
        _ => None,
    }
}

fn commit_current_param(os: &mut Cg50Os, param_idx: usize) {
    if let Some(v) = parse_param_value(&os.conic.edit.buf, &os.ctx) {
        let valid = match (os.conic.kind, param_idx) {
            (0, 0) | (1, 0) | (2 | 3, 0 | 1) => v.abs() >= 1e-6,
            _ => true,
        };
        if valid {
            os.conic.params[param_idx] = if os.conic.kind == 1 && param_idx == 0 { v.abs() } else { v };
        }
    }
}

fn select_kind(os: &mut Cg50Os, new_kind: usize) {
    let k = new_kind % 4;
    if k != os.conic.kind {
        os.conic.kind = k;
        os.conic.params = default_params_for(k);
        os.conic.row = 0;
        os.conic.editing = false;
        os.conic.edit.clear();
    }
}

fn enter_plot(os: &mut Cg50Os) {
    os.conic.editing = false;
    os.conic.edit.set(&PlotState::default().encode());
    os.conic.view = ConicView::Plot;
}

fn leave_plot_to_edit(os: &mut Cg50Os) {
    os.conic.editing = false;
    os.conic.edit.clear();
    os.conic.view = ConicView::Edit;
}

pub fn handle_conic_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    match os.conic.view {
        ConicView::Select => handle_select_key(os, key),
        ConicView::Edit => handle_edit_key(os, key, shift, alpha),
        ConicView::Plot => handle_plot_key(os, key, shift),
    }
}

fn handle_select_key(os: &mut Cg50Os, key: KeyId) {
    match key {
        KeyId::Up => select_kind(os, (os.conic.kind + 3) % 4),
        KeyId::Down => select_kind(os, (os.conic.kind + 1) % 4),
        KeyId::Key1 => select_kind(os, 0),
        KeyId::Key2 => select_kind(os, 1),
        KeyId::Key3 => select_kind(os, 2),
        KeyId::Key4 => select_kind(os, 3),
        KeyId::Exe | KeyId::F6 => {
            os.conic.view = ConicView::Edit;
            os.conic.row = 0;
            os.conic.editing = false;
            os.conic.edit.clear();
        }
        _ => {}
    }
}

fn handle_edit_key(os: &mut Cg50Os, key: KeyId, shift: bool, alpha: bool) {
    let rows = active_param_rows(os.conic.kind);
    let n = rows.len();
    let row = os.conic.row.min(n - 1);
    os.conic.row = row;
    let param_idx = rows[row].0;

    if shift && key == KeyId::F6 {
        if os.conic.editing {
            commit_current_param(os, param_idx);
        }
        enter_plot(os);
        return;
    }

    if os.conic.editing {
        match key {
            KeyId::Exit => {
                os.conic.editing = false;
                os.conic.edit.clear();
            }
            KeyId::AcOn => os.conic.edit.clear(),
            KeyId::Del => os.conic.edit.backspace(),
            KeyId::Left => os.conic.edit.move_left(),
            KeyId::Right => os.conic.edit.move_right(),
            KeyId::Up => {
                commit_current_param(os, param_idx);
                os.conic.editing = false;
                os.conic.edit.clear();
                os.conic.row = (row + n - 1) % n;
            }
            KeyId::Down => {
                commit_current_param(os, param_idx);
                os.conic.editing = false;
                os.conic.edit.clear();
                os.conic.row = (row + 1) % n;
            }
            KeyId::Exe => {
                commit_current_param(os, param_idx);
                os.conic.editing = false;
                os.conic.edit.clear();
                os.conic.row = (row + 1) % n;
            }
            KeyId::F6 => {
                commit_current_param(os, param_idx);
                enter_plot(os);
            }
            _ => {
                if let Some(tok) = key_to_token(key, shift, alpha) {
                    os.conic.edit.insert_str(tok);
                }
            }
        }
        return;
    }

    match key {
        KeyId::Exit | KeyId::F3 => {
            os.conic.view = ConicView::Select;
            os.conic.edit.clear();
        }
        KeyId::Up => os.conic.row = (row + n - 1) % n,
        KeyId::Down => os.conic.row = (row + 1) % n,
        KeyId::F1 | KeyId::Left | KeyId::Right => {
            let cur = format_f64(os.conic.params[param_idx], os.setup.display_fmt);
            os.conic.edit.set(&cur);
            if key == KeyId::Left {
                os.conic.edit.move_left();
            }
            os.conic.editing = true;
        }
        KeyId::F2 | KeyId::Del | KeyId::AcOn => {
            os.conic.params[param_idx] = default_params_for(os.conic.kind)[param_idx];
        }
        KeyId::F6 | KeyId::Exe => enter_plot(os),
        _ => {
            if let Some(tok) = key_to_token(key, shift, alpha) {
                os.conic.edit.set(tok);
                os.conic.editing = true;
            }
        }
    }
}

fn handle_plot_key(os: &mut Cg50Os, key: KeyId, shift: bool) {
    let mut st = PlotState::decode(&os.conic.edit.buf);

    if shift && key == KeyId::F5 {
        st.gsolve = match st.gsolve {
            GSolveMode::None => GSolveMode::Foci,
            GSolveMode::Foci => GSolveMode::Vtx,
            GSolveMode::Vtx => GSolveMode::Ctr,
            GSolveMode::Ctr => GSolveMode::Ecc,
            GSolveMode::Ecc => GSolveMode::None,
        };
        st.pt_idx = 0;
        os.conic.edit.set(&st.encode());
        return;
    }
    if shift && key == KeyId::F6 {
        leave_plot_to_edit(os);
        return;
    }

    let vp = compute_viewport(os.conic.kind, os.conic.params, st);
    let step_x = (vp.xmax - vp.xmin) * 0.12;
    let step_y = (vp.ymax - vp.ymin) * 0.12;

    match key {
        KeyId::Exit | KeyId::F6 => {
            leave_plot_to_edit(os);
            return;
        }
        KeyId::F1 => {
            st.gsolve = if st.gsolve == GSolveMode::Foci { GSolveMode::None } else { GSolveMode::Foci };
            st.pt_idx = 0;
        }
        KeyId::F2 => {
            st.gsolve = if st.gsolve == GSolveMode::Vtx { GSolveMode::None } else { GSolveMode::Vtx };
            st.pt_idx = 0;
        }
        KeyId::F3 => {
            st.gsolve = if st.gsolve == GSolveMode::Ctr { GSolveMode::None } else { GSolveMode::Ctr };
            st.pt_idx = 0;
        }
        KeyId::F4 => {
            st.gsolve = if st.gsolve == GSolveMode::Ecc { GSolveMode::None } else { GSolveMode::Ecc };
            st.pt_idx = 0;
        }
        KeyId::Left => {
            let count = gsolve_point_count(os.conic.kind, os.conic.params, st.gsolve);
            if count > 1 {
                st.pt_idx = (st.pt_idx + count - 1) % count;
            } else {
                st.pan_x -= step_x;
            }
        }
        KeyId::Right => {
            let count = gsolve_point_count(os.conic.kind, os.conic.params, st.gsolve);
            if count > 1 {
                st.pt_idx = (st.pt_idx + 1) % count;
            } else {
                st.pan_x += step_x;
            }
        }
        KeyId::Up => st.pan_y += step_y,
        KeyId::Down => st.pan_y -= step_y,
        KeyId::Add => st.zoom = (st.zoom * 0.75).max(0.15),
        KeyId::Sub => st.zoom = (st.zoom * 1.3333).min(12.0),
        KeyId::AcOn => st = PlotState::default(),
        _ => {}
    }
    os.conic.edit.set(&st.encode());
}

fn gsolve_point_count(kind: usize, params: [f64; 4], mode: GSolveMode) -> usize {
    match mode {
        GSolveMode::Foci => conic_foci(kind, params).len(),
        GSolveMode::Vtx => conic_vertices(kind, params).len(),
        _ => 0,
    }
}

pub fn render_conic(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    match os.conic.view {
        ConicView::Select => render_select(os, c),
        ConicView::Edit => render_edit(os, c),
        ConicView::Plot => render_plot(os, c),
    }
}

fn render_select(os: &Cg50Os, c: &mut Canvas) {
    // Authentic Casio sub-header bar
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, "CONIC GRAPHS", CASIO_BLUE_DARK, 1);
    c.draw_text_right(374, BODY_Y + 6, &format!("Select  {}/4", os.conic.kind + 1), INK_MUTED, 1);

    let (x0, y0, tw, rh) = (8, BODY_Y + 25, 368, 33);
    c.stroke_rect(x0, y0, tw, rh * 4 + 1, SOFTKEY_BORDER);

    for i in 0..4 {
        let ry = y0 + (i as i32) * rh;
        let sel = i == os.conic.kind;
        let bg = if sel { CASIO_BLUE_DARK } else if i % 2 == 1 { ROW_ALT } else { WHITE };
        c.fill_rect(x0 + 1, ry + 1, tw - 2, rh - 1, bg);
        if i > 0 {
            c.fill_rect(x0 + 1, ry, tw - 2, 1, CARD_BORDER);
        }

        // Crisp mini conic diagram thumbnail on left of each row
        let (bx, by, bw, bh) = (x0 + 5, ry + 4, 48, 25);
        draw_mini_conic_diagram(c, i, default_params_for(i), bx, by, bw, bh, sel);

        // Formula (Natural Display stacked fractions for Ellipse/Hyperbola when math_io is on)
        let fg = if sel { WHITE } else { BLACK };
        if os.setup.math_io && i >= 2 {
            draw_math_line(c, x0 + 60, ry + 17, 224, CONIC_FORMULAS_MATH[i], None, 1, fg, CASIO_BLUE);
        } else {
            c.draw_text(x0 + 60, ry + 13, CONIC_FORMULAS_LIN[i], fg, 1);
        }

        // Right-aligned conic type badge
        let badge_col = if sel { SHIFT_YELLOW } else { CASIO_BLUE_DARK };
        c.draw_text_right(x0 + tw - 8, ry + 13, CONIC_TYPES[i], badge_col, 1);
    }

    draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::selected("OPEN")]);
}

fn render_edit(os: &Cg50Os, c: &mut Canvas) {
    let kind = os.conic.kind.min(3);
    let rows = active_param_rows(kind);
    let active_row = os.conic.row.min(rows.len() - 1);

    // 1. Crisp Casio header bar
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, &format!("Conic: {}", CONIC_TYPES[kind]), CASIO_BLUE_DARK, 1);
    if os.conic.editing {
        c.draw_text_right(374, BODY_Y + 6, "EDIT  [EXE]:Set", CASIO_BLUE, 1);
    } else {
        c.draw_text_right(374, BODY_Y + 6, "F6:DRAW", INK_MUTED, 1);
    }

    // 2. Formula + Iconic Casio Mini Conic Diagram Preview card
    let (cx0, cy0, cw, ch) = (8, BODY_Y + 24, 368, 52);
    c.fill_rect(cx0, cy0, cw, ch, WHITE);
    c.stroke_rect(cx0, cy0, cw, ch, SOFTKEY_BORDER);
    c.fill_rect(cx0, cy0, cw, 2, CASIO_BLUE);

    let div_x = cx0 + 268;
    c.fill_rect(div_x, cy0 + 2, 1, ch - 3, CARD_BORDER);

    // Live parameter preview while actively editing a numeric value
    let mut preview_params = os.conic.params;
    if os.conic.editing {
        let param_idx = rows[active_row].0;
        if let Some(v) = parse_param_value(&os.conic.edit.buf, &os.ctx) {
            let valid = match (kind, param_idx) {
                (0, 0) | (1, 0) | (2 | 3, 0 | 1) => v.abs() >= 1e-6,
                _ => true,
            };
            if valid {
                preview_params[param_idx] = if kind == 1 && param_idx == 0 { v.abs() } else { v };
            }
        }
    }

    // Left: Standard equation formula + live geometric summary
    if os.setup.math_io && kind >= 2 {
        draw_math_line(c, cx0 + 12, cy0 + 18, 246, CONIC_FORMULAS_MATH[kind], None, 1, BLACK, CASIO_BLUE);
        c.draw_text(cx0 + 12, cy0 + 37, &edit_live_summary(kind, preview_params, os.setup.display_fmt), CASIO_BLUE_DARK, 1);
    } else {
        c.draw_text(cx0 + 12, cy0 + 11, CONIC_FORMULAS_LIN[kind], BLACK, 1);
        c.draw_text(cx0 + 12, cy0 + 31, &edit_live_summary(kind, preview_params, os.setup.display_fmt), CASIO_BLUE_DARK, 1);
    }

    // Right: Iconic live mini conic diagram preview
    draw_mini_conic_diagram(c, kind, preview_params, div_x + 4, cy0 + 4, cw - 276, ch - 8, false);

    // 3. Bordered Parameter Table (A/R, B, H, K) with solid CASIO_BLUE_DARK active row
    let rh = if rows.len() <= 3 { 24 } else { 20 };
    let y0 = BODY_Y + 80;
    let total_h = rh * (rows.len() as i32) + 1;
    let (tx0, tw, sym_w) = (8, 368, 40);
    c.stroke_rect(tx0, y0, tw, total_h, SOFTKEY_BORDER);
    c.fill_rect(tx0 + sym_w, y0, 1, total_h, SOFTKEY_BORDER);

    for (i, &(param_idx, sym, desc)) in rows.iter().enumerate() {
        let ry = y0 + (i as i32) * rh;
        let sel = i == active_row;
        let text_y = ry + (rh - 7) / 2;

        // Left symbol cell
        c.fill_rect(tx0 + 1, ry + 1, sym_w - 1, rh - 1, if sel { CASIO_BLUE_LIGHT } else { ROW_ALT });
        c.draw_text_centered(tx0 + sym_w / 2, text_y, sym, CASIO_BLUE_DARK, 1);

        // Right value cell
        let val_bg = if sel { CASIO_BLUE_DARK } else if i % 2 == 1 { ROW_ALT } else { WHITE };
        c.fill_rect(tx0 + sym_w + 1, ry + 1, tw - sym_w - 2, rh - 1, val_bg);

        if i > 0 {
            c.fill_rect(tx0 + 1, ry, sym_w - 1, 1, CARD_BORDER);
            c.fill_rect(tx0 + sym_w + 1, ry, tw - sym_w - 2, 1, CARD_BORDER);
        }

        c.draw_text(tx0 + sym_w + 8, text_y, ":", if sel { WHITE } else { INK_MUTED }, 1);
        let desc_col = if sel { [184, 210, 248, 255] } else { INK_MUTED };
        c.draw_text(tx0 + sym_w + 20, text_y, desc, desc_col, 1);

        if sel && os.conic.editing {
            let buf = &os.conic.edit.buf;
            let text_w = Canvas::measure_text(buf, 1);
            let right_x = tx0 + tw - 10;
            let start_x = (right_x - text_w).max(tx0 + sym_w + 92);
            c.draw_text(start_x, text_y, buf, SHIFT_YELLOW, 1);
            // Draw crisp 1px white I-beam cursor in the exact inter-character gutter so it never covers glyphs
            let cur_x = (start_x + (os.conic.edit.cursor as i32) * 7 - 1).clamp(tx0 + sym_w + 90, tx0 + tw - 7);
            c.fill_rect(cur_x, ry + 3, 1, rh - 5, WHITE);
            c.fill_rect(cur_x - 1, ry + 3, 3, 1, WHITE);
            c.fill_rect(cur_x - 1, ry + rh - 3, 3, 1, WHITE);
        } else {
            let val_txt = format_f64(os.conic.params[param_idx], os.setup.display_fmt);
            c.draw_text_right(tx0 + tw - 8, text_y, &val_txt, if sel { WHITE } else { BLACK }, 1);
        }
    }

    draw_softkey_bar(c, &[
        SoftKey::action("EDIT"),
        SoftKey::action("CLR"),
        SoftKey::action("TYPE"),
        None,
        None,
        SoftKey::selected("DRAW"),
    ]);
}

fn edit_live_summary(kind: usize, params: [f64; 4], fmt: DisplayFormat) -> String {
    let (a, b, h, k) = safe_params(kind, params);
    let hs = fmt_compact(h, fmt);
    let ks = fmt_compact(k, fmt);
    match kind {
        0 => {
            let dir = if a > 0.0 { "Opens Up" } else { "Opens Down" };
            format!("{dir}  Vtx({hs},{ks})")
        }
        1 => format!("Ctr({hs},{ks})  R={}", fmt_compact(a, fmt)),
        2 => {
            let orient = if (a - b).abs() < 1e-9 {
                "Circle"
            } else if a > b {
                "Horiz Major"
            } else {
                "Vert Major"
            };
            format!("Ctr({hs},{ks})  {orient}")
        }
        _ => format!("Ctr({hs},{ks})  Asym:±{}", fmt_compact(b / a, fmt)),
    }
}

/// Draw the iconic Casio mini conic diagram preview inside `(bx, by, bw, bh)`.
fn draw_mini_conic_diagram(
    c: &mut Canvas,
    kind: usize,
    params: [f64; 4],
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    on_dark_row: bool,
) {
    let (a, b, _, _) = safe_params(kind, params);
    c.fill_rect(bx, by, bw, bh, [250, 252, 255, 255]);
    c.stroke_rect(bx, by, bw, bh, if on_dark_row { [138, 184, 248, 255] } else { CARD_BORDER });

    let clip = ClipRect { x0: bx + 1, y0: by + 1, x1: bx + bw - 1, y1: by + bh - 1 };
    let cx = bx + bw / 2;
    let cy = by + bh / 2;

    // Mini axes with arrowheads
    c.draw_line_clipped(bx + 3, cy, bx + bw - 4, cy, [168, 178, 196, 255], clip);
    c.draw_line_clipped(cx, by + 3, cx, by + bh - 4, [168, 178, 196, 255], clip);
    // Tiny arrowheads
    c.set_pixel(bx + bw - 5, cy - 1, AXIS_GRAY);
    c.set_pixel(bx + bw - 5, cy + 1, AXIS_GRAY);
    c.set_pixel(cx - 1, by + 4, AXIS_GRAY);
    c.set_pixel(cx + 1, by + 4, AXIS_GRAY);

    let rx_max = ((bw - 12) as f64 * 0.5).max(6.0);
    let ry_max = ((bh - 8) as f64 * 0.5).max(5.0);
    let thick = bh > 28;
    let draw_seg = |c: &mut Canvas, x0: f64, y0: f64, x1: f64, y1: f64| {
        if thick {
            draw_clipped_thick(c, x0, y0, x1, y1, CASIO_ORANGE, clip);
        } else if let Some((ix0, iy0, ix1, iy1)) = clip_segment_f64(x0, y0, x1, y1, clip) {
            c.draw_line_clipped(ix0, iy0, ix1, iy1, CASIO_ORANGE, clip);
        }
    };

    match kind {
        0 => {
            // Parabola: opens up when A > 0, down when A < 0
            let sign = if a >= 0.0 { 1.0 } else { -1.0 };
            let vy = cy as f64 + sign * (ry_max * 0.55);
            let span_x = rx_max * 0.78;
            let height = ry_max * 1.45;
            let mut prev: Option<(f64, f64)> = None;
            for i in 0..=40 {
                let u = -1.0 + 2.0 * (i as f64 / 40.0);
                let px = cx as f64 + u * span_x;
                let py = vy - sign * (u * u) * height;
                if let Some((lx, ly)) = prev {
                    draw_seg(c, lx, ly, px, py);
                }
                prev = Some((px, py));
            }
            let fy = (vy - sign * (height * 0.36)) as i32;
            c.fill_circle(cx, fy, 1, CASIO_RED);
            c.set_pixel(cx, vy as i32, CASIO_BLUE);
        }
        1 => {
            // Circle with diagonal radius line
            let r = rx_max.min(ry_max) * 0.90;
            let mut prev: Option<(f64, f64)> = None;
            for i in 0..=56 {
                let t = (i as f64 / 56.0) * std::f64::consts::TAU;
                let px = cx as f64 + r * t.cos();
                let py = cy as f64 - r * t.sin();
                if let Some((lx, ly)) = prev {
                    draw_seg(c, lx, ly, px, py);
                }
                prev = Some((px, py));
            }
            draw_dashed_line(c, cx as f64, cy as f64, cx as f64 + r * 0.78, cy as f64 - r * 0.62, CASIO_BLUE, clip);
            c.fill_circle(cx, cy, 1, CASIO_BLUE);
        }
        2 => {
            // Ellipse reflecting actual aspect ratio of |A| vs |B|
            let ratio = (a / b).clamp(0.45, 2.2);
            let (erx, ery) = if ratio >= 1.0 {
                let erx = rx_max * 0.88;
                let ery = (erx / ratio).min(ry_max * 0.86).max(ry_max * 0.45);
                (erx, ery)
            } else {
                let ery = ry_max * 0.86;
                let erx = (ery * ratio).min(rx_max * 0.85).max(rx_max * 0.38);
                (erx, ery)
            };
            let mut prev: Option<(f64, f64)> = None;
            for i in 0..=56 {
                let t = (i as f64 / 56.0) * std::f64::consts::TAU;
                let px = cx as f64 + erx * t.cos();
                let py = cy as f64 - ery * t.sin();
                if let Some((lx, ly)) = prev {
                    draw_seg(c, lx, ly, px, py);
                }
                prev = Some((px, py));
            }
            if erx >= ery {
                let f = (erx * erx - ery * ery).max(0.0).sqrt().min(erx - 2.0);
                c.fill_circle(cx - f as i32, cy, 1, CASIO_RED);
                c.fill_circle(cx + f as i32, cy, 1, CASIO_RED);
            } else {
                let f = (ery * ery - erx * erx).max(0.0).sqrt().min(ery - 2.0);
                c.fill_circle(cx, cy - f as i32, 1, CASIO_RED);
                c.fill_circle(cx, cy + f as i32, 1, CASIO_RED);
            }
        }
        _ => {
            // Hyperbola with subtle asymptotes and two branches
            let slope = (b / a).clamp(0.4, 2.0);
            let dx = rx_max;
            let dy = (dx * slope).min(ry_max);
            draw_dashed_line(c, cx as f64 - dx, cy as f64 + dy, cx as f64 + dx, cy as f64 - dy, [188, 200, 220, 255], clip);
            draw_dashed_line(c, cx as f64 - dx, cy as f64 - dy, cx as f64 + dx, cy as f64 + dy, [188, 200, 220, 255], clip);
            let ha = (rx_max * 0.36).max(4.0);
            let hb = (ha * slope).min(ry_max * 0.76).max(3.5);
            for side in [-1.0f64, 1.0] {
                let mut prev: Option<(f64, f64)> = None;
                for i in 0..=28 {
                    let u = -1.6 + 3.2 * (i as f64 / 28.0);
                    let px = cx as f64 + side * ha * u.cosh();
                    let py = cy as f64 - hb * u.sinh();
                    if let Some((lx, ly)) = prev {
                        draw_seg(c, lx, ly, px, py);
                    }
                    prev = Some((px, py));
                }
            }
            let f = (ha.hypot(hb)).min(rx_max - 2.0);
            c.fill_circle(cx - f as i32, cy, 1, CASIO_RED);
            c.fill_circle(cx + f as i32, cy, 1, CASIO_RED);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Viewport {
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
    px_per_unit: f64,
}

impl Viewport {
    fn map_x(&self, x: f64) -> f64 {
        (x - self.xmin) * self.px_per_unit
    }

    fn map_y(&self, y: f64) -> f64 {
        (BODY_Y as f64) + (self.ymax - y) * self.px_per_unit
    }
}

fn compute_viewport(kind: usize, params: [f64; 4], st: PlotState) -> Viewport {
    let (a, b, h, k) = safe_params(kind, params);
    let aspect = 384.0 / (BODY_H as f64);

    let (base_cy, base_span_y) = match kind {
        0 => {
            let p = 1.0 / (4.0 * a);
            let span = (p.abs() * 3.4).max(2.2 / a.abs().sqrt()).clamp(3.2, 200.0);
            // Frame vertex cleanly with opening direction and directrix visible above bottom bar
            (k + p.signum() * span * 0.28, span)
        }
        1 => {
            let span = (a * 1.48).max(1.5);
            (k - span * 0.06, span)
        }
        2 => {
            let span = (b * 1.50).max(a * 1.35 / aspect).max(1.5);
            (k - span * 0.06, span)
        }
        _ => {
            let c_dist = a.hypot(b);
            let span = (b * 2.15).max(c_dist * 1.65 / aspect).max(2.5);
            (k - span * 0.04, span)
        }
    };

    let span_y = (base_span_y * st.zoom).max(0.25);
    let span_x = span_y * aspect;
    let cx = h + st.pan_x;
    let cy = base_cy + st.pan_y;
    let px_per_unit = (BODY_H as f64) / (2.0 * span_y);

    Viewport { xmin: cx - span_x, xmax: cx + span_x, ymin: cy - span_y, ymax: cy + span_y, px_per_unit }
}

fn nice_grid_step(px_per_unit: f64) -> f64 {
    let target = 28.0 / px_per_unit.max(1e-6);
    let pow10 = 10.0_f64.powf(target.log10().floor());
    let norm = target / pow10;
    let mult = if norm <= 1.25 { 1.0 } else if norm <= 2.6 { 2.0 } else if norm <= 6.0 { 5.0 } else { 10.0 };
    (mult * pow10).max(1e-4)
}

fn render_plot(os: &Cg50Os, c: &mut Canvas) {
    let kind = os.conic.kind.min(3);
    let st = PlotState::decode(&os.conic.edit.buf);
    let vp = compute_viewport(kind, os.conic.params, st);
    let clip = ClipRect { x0: 0, y0: BODY_Y, x1: 384, y1: SOFTKEY_Y };

    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);

    let step = nice_grid_step(vp.px_per_unit);
    let grid_dot_col = [206, 218, 234, 255];
    let grid_inter_col = [166, 182, 206, 255];

    // 1. Crisp Casio dotted grid
    if os.setup.grid {
        let mut gx = (vp.xmin / step).ceil() * step;
        let mut nx = 0;
        while gx <= vp.xmax && nx < 80 {
            let sx = vp.map_x(gx).round() as i32;
            if sx >= 0 && sx < 384 {
                let mut py = BODY_Y;
                while py < SOFTKEY_Y {
                    c.set_pixel(sx, py, grid_dot_col);
                    py += 4;
                }
            }
            gx += step;
            nx += 1;
        }
        let mut gy = (vp.ymin / step).ceil() * step;
        let mut ny = 0;
        while gy <= vp.ymax && ny < 80 {
            let sy = vp.map_y(gy).round() as i32;
            if sy >= BODY_Y && sy < SOFTKEY_Y {
                let mut px = 0;
                while px < 384 {
                    c.set_pixel(px, sy, grid_dot_col);
                    px += 4;
                }
            }
            gy += step;
            ny += 1;
        }
        // Highlight grid intersections with crisp 1px Casio dots
        let mut gx = (vp.xmin / step).ceil() * step;
        let mut ix = 0;
        while gx <= vp.xmax && ix < 60 {
            let sx = vp.map_x(gx).round() as i32;
            let mut gy = (vp.ymin / step).ceil() * step;
            let mut iy = 0;
            while gy <= vp.ymax && iy < 60 {
                let sy = vp.map_y(gy).round() as i32;
                if sx >= 0 && sx < 384 && sy >= BODY_Y && sy < SOFTKEY_Y {
                    c.set_pixel(sx, sy, grid_inter_col);
                }
                gy += step;
                iy += 1;
            }
            gx += step;
            ix += 1;
        }
    }

    // 2. Crisp X/Y axes, tick marks, arrowheads & scale labels
    let ox = vp.map_x(0.0).round() as i32;
    let oy = vp.map_y(0.0).round() as i32;
    if os.setup.axes {
        let show_x_axis = oy >= BODY_Y && oy < SOFTKEY_Y;
        let show_y_axis = ox >= 0 && ox < 384;
        if show_x_axis {
            c.fill_rect(0, oy, 384, 1, AXIS_GRAY);
            // X-axis arrowhead
            c.draw_line_clipped(378, oy - 3, 382, oy, AXIS_GRAY, clip);
            c.draw_line_clipped(378, oy + 3, 382, oy, AXIS_GRAY, clip);
            if os.setup.labels && oy >= BODY_Y + 12 && oy < SOFTKEY_Y - 26 {
                c.draw_text(373, oy - 11, "X", AXIS_GRAY, 1);
            }
        }
        if show_y_axis {
            c.fill_rect(ox, BODY_Y, 1, BODY_H, AXIS_GRAY);
            // Y-axis arrowhead
            c.draw_line_clipped(ox - 3, BODY_Y + 5, ox, BODY_Y + 1, AXIS_GRAY, clip);
            c.draw_line_clipped(ox + 3, BODY_Y + 5, ox, BODY_Y + 1, AXIS_GRAY, clip);
            if os.setup.labels && ox >= 10 && ox < 368 {
                c.draw_text(ox + 5, BODY_Y + 3, "Y", AXIS_GRAY, 1);
            }
        }

        let label_every = if step * vp.px_per_unit < 28.0 { 2 } else { 1 };
        let bottom_safe = if st.gsolve == GSolveMode::None { SOFTKEY_Y - 11 } else { SOFTKEY_Y - 30 };

        if show_x_axis {
            let k0 = (vp.xmin / step).ceil() as i64;
            let k1 = (vp.xmax / step).floor() as i64;
            for k in k0..=k1.min(k0 + 80) {
                if k == 0 { continue; }
                let gx = (k as f64) * step;
                let sx = vp.map_x(gx).round() as i32;
                if sx > 4 && sx < 376 {
                    c.fill_rect(sx, oy - 2, 1, 5, AXIS_GRAY);
                    if os.setup.labels && (k.abs() % label_every == 0) && oy + 12 < bottom_safe {
                        let lbl = fmt_tick(gx);
                        let lw = Canvas::measure_text(&lbl, 1);
                        if sx - lw / 2 >= 2 && sx + lw / 2 <= 376 {
                            c.draw_text_centered(sx, oy + 4, &lbl, INK_MUTED, 1);
                        }
                    }
                }
            }
        }
        if show_y_axis {
            let k0 = (vp.ymin / step).ceil() as i64;
            let k1 = (vp.ymax / step).floor() as i64;
            for k in k0..=k1.min(k0 + 80) {
                if k == 0 { continue; }
                let gy = (k as f64) * step;
                let sy = vp.map_y(gy).round() as i32;
                if sy > BODY_Y + 12 && sy < bottom_safe {
                    c.fill_rect(ox - 2, sy, 5, 1, AXIS_GRAY);
                    if os.setup.labels && (k.abs() % label_every == 0) {
                        let lbl = fmt_tick(gy);
                        let lw = Canvas::measure_text(&lbl, 1);
                        if ox - 5 - lw >= 2 {
                            c.draw_text_right(ox - 4, sy - 3, &lbl, INK_MUTED, 1);
                        } else if ox + 5 + lw <= 380 {
                            c.draw_text(ox + 5, sy - 3, &lbl, INK_MUTED, 1);
                        }
                    }
                }
            }
        }
    }

    // 3. Auxiliary geometric guide lines (asymptotes / directrix / symmetry / radius)
    draw_conic_guides(c, kind, os.conic.params, st.gsolve, vp, clip);

    // 4. Smooth 2px conic curve
    draw_conic_curve(c, kind, os.conic.params, vp, clip);

    // 5. G-Solve markers + Casio bottom coordinate bar
    render_gsolve_overlay(os, c, kind, st, vp, clip);

    // 6. Top-left compact equation pill
    let eq_pill = format_plot_equation(kind, os.conic.params, os.setup.display_fmt);
    let pill_w = (Canvas::measure_text(&eq_pill, 1) + 10).min(210);
    c.fill_rect(5, BODY_Y + 3, pill_w, 14, [255, 255, 255, 240]);
    c.stroke_rect(5, BODY_Y + 3, pill_w, 14, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, &eq_pill, CASIO_BLUE_DARK, 1);

    // 7. Authentic Casio Conic G-Solve softkeys
    let sk = |m: GSolveMode, lbl: &'static str| {
        if st.gsolve == m { SoftKey::selected(lbl) } else { SoftKey::action(lbl) }
    };
    draw_softkey_bar(c, &[
        sk(GSolveMode::Foci, "FOCI"),
        sk(GSolveMode::Vtx, "VTX"),
        sk(GSolveMode::Ctr, "CTR"),
        sk(GSolveMode::Ecc, "ECC"),
        None,
        SoftKey::action("EXIT"),
    ]);
}

fn draw_conic_guides(
    c: &mut Canvas,
    kind: usize,
    params: [f64; 4],
    gsolve: GSolveMode,
    vp: Viewport,
    clip: ClipRect,
) {
    let (a, b, h, k) = safe_params(kind, params);
    match kind {
        0 => {
            if matches!(gsolve, GSolveMode::Foci | GSolveMode::Ecc) {
                let dir_y = k - 1.0 / (4.0 * a);
                let sy = vp.map_y(dir_y);
                draw_dashed_line(c, 0.0, sy, 383.0, sy, CASIO_BLUE, clip);
            }
            if matches!(gsolve, GSolveMode::Ctr | GSolveMode::Vtx) {
                let sx = vp.map_x(h);
                draw_dashed_line(c, sx, BODY_Y as f64, sx, (SOFTKEY_Y - 1) as f64, [130, 168, 228, 255], clip);
            }
        }
        1 => {
            if matches!(gsolve, GSolveMode::Foci | GSolveMode::Ctr | GSolveMode::Ecc) {
                // Draw diagonal 35-degree dashed radius segment so it stands cleanly clear of X/Y axes
                let (rx_end, ry_end) = (h + a * 0.81915, k + a * 0.57358);
                let (x0, y0, x1, y1) = (vp.map_x(h), vp.map_y(k), vp.map_x(rx_end), vp.map_y(ry_end));
                draw_dashed_line(c, x0, y0, x1, y1, CASIO_BLUE, clip);
                let (mx, my) = (((x0 + x1) * 0.5).round() as i32, ((y0 + y1) * 0.5).round() as i32);
                if mx >= 8 && mx <= 372 && my >= BODY_Y + 12 && my <= SOFTKEY_Y - 30 {
                    c.fill_rect(mx - 2, my - 10, 9, 9, [255, 255, 255, 235]);
                    c.draw_text(mx, my - 9, "R", CASIO_BLUE, 1);
                }
            }
        }
        2 => {
            if gsolve == GSolveMode::Ctr {
                draw_dashed_line(c, vp.map_x(h - a), vp.map_y(k), vp.map_x(h + a), vp.map_y(k), [130, 168, 228, 255], clip);
                draw_dashed_line(c, vp.map_x(h), vp.map_y(k - b), vp.map_x(h), vp.map_y(k + b), [130, 168, 228, 255], clip);
            }
        }
        _ => {
            let asym_col = if matches!(gsolve, GSolveMode::Ctr | GSolveMode::Ecc) {
                CASIO_BLUE
            } else {
                [188, 202, 224, 255]
            };
            let slope = b / a;
            for sign in [-1.0f64, 1.0] {
                let y0 = k + sign * slope * (vp.xmin - h);
                let y1 = k + sign * slope * (vp.xmax - h);
                draw_dashed_line(c, vp.map_x(vp.xmin), vp.map_y(y0), vp.map_x(vp.xmax), vp.map_y(y1), asym_col, clip);
            }
        }
    }
}

fn draw_conic_curve(c: &mut Canvas, kind: usize, params: [f64; 4], vp: Viewport, clip: ClipRect) {
    let (a, b, h, k) = safe_params(kind, params);
    match kind {
        0 => {
            // Parabola: sample at 0.5px horizontal resolution for silky smooth curve
            let steps = 512;
            let mut prev: Option<(f64, f64)> = None;
            for i in 0..=steps {
                let x = vp.xmin + (i as f64 / steps as f64) * (vp.xmax - vp.xmin);
                let y = a * (x - h).powi(2) + k;
                let (px, py) = (vp.map_x(x), vp.map_y(y));
                if let Some((lx, ly)) = prev {
                    draw_clipped_thick(c, lx, ly, px, py, CASIO_ORANGE, clip);
                }
                prev = Some((px, py));
            }
        }
        1 | 2 => {
            let (rx, ry) = if kind == 1 { (a, a) } else { (a, b) };
            let steps = 240;
            let mut prev: Option<(f64, f64)> = None;
            for i in 0..=steps {
                let t = (i as f64 / steps as f64) * std::f64::consts::TAU;
                let (px, py) = (vp.map_x(h + rx * t.cos()), vp.map_y(k + ry * t.sin()));
                if let Some((lx, ly)) = prev {
                    draw_clipped_thick(c, lx, ly, px, py, CASIO_ORANGE, clip);
                }
                prev = Some((px, py));
            }
        }
        _ => {
            // Hyperbola: left and right branches separately, full viewport coverage
            let x_ext = ((vp.xmin - h).abs().max((vp.xmax - h).abs()) / a).max(1.0);
            let y_ext = ((vp.ymin - k).abs().max((vp.ymax - k).abs()) / b).max(1.0);
            let u_max = x_ext.acosh().max(y_ext.asinh()).max(2.0).min(8.0) + 0.2;
            let steps = 200;
            for side in [-1.0f64, 1.0] {
                let mut prev: Option<(f64, f64)> = None;
                for i in 0..=steps {
                    let u = -u_max + 2.0 * u_max * (i as f64 / steps as f64);
                    let x = h + side * a * u.cosh();
                    let y = k + b * u.sinh();
                    let (px, py) = (vp.map_x(x), vp.map_y(y));
                    if let Some((lx, ly)) = prev {
                        draw_clipped_thick(c, lx, ly, px, py, CASIO_ORANGE, clip);
                    }
                    prev = Some((px, py));
                }
            }
        }
    }
}

fn render_gsolve_overlay(
    os: &Cg50Os,
    c: &mut Canvas,
    kind: usize,
    st: PlotState,
    vp: Viewport,
    clip: ClipRect,
) {
    if st.gsolve == GSolveMode::None {
        return;
    }
    let (a, b, h, k) = safe_params(kind, os.conic.params);
    let fmt = os.setup.display_fmt;

    match st.gsolve {
        GSolveMode::Foci => {
            let pts = conic_foci(kind, os.conic.params);
            let idx = st.pt_idx.min(pts.len().saturating_sub(1));
            for (i, &(fx, fy)) in pts.iter().enumerate() {
                if i != idx {
                    draw_secondary_marker(c, vp.map_x(fx), vp.map_y(fy), CASIO_RED, clip);
                }
            }
            if let Some(&(fx, fy)) = pts.get(idx) {
                let tag = if pts.len() > 1 { if idx == 0 { "F1" } else { "F2" } } else { "F" };
                draw_active_marker(c, vp.map_x(fx), vp.map_y(fy), CASIO_RED, tag, clip);
                let xs = fmt_coord(fx, fmt);
                let ys = fmt_coord(fy, fmt);
                let left = match kind {
                    0 => format!("Focus  X={xs}  Y={ys}"),
                    1 => format!("Focus(Ctr)  X={xs}  Y={ys}"),
                    _ => {
                        let n = if pts.len() > 1 { format!("{}", idx + 1) } else { String::new() };
                        format!("Focus{n}  X={xs}  Y={ys}")
                    }
                };
                let right = match kind {
                    0 => format!("Dir:Y={}", fmt_compact(k - 1.0 / (4.0 * a), fmt)),
                    1 => format!("Radius R={}", fmt_compact(a, fmt)),
                    _ if pts.len() > 1 => {
                        let ex = exact_pair_hint(fx, fy, os.setup.math_io);
                        if let Some(es) = ex { format!("{es} ◀▶") } else { format!("{}/{} ◀▶", idx + 1, pts.len()) }
                    }
                    _ => String::new(),
                };
                draw_coord_bar(c, CASIO_RED, &left, &right, None);
            }
        }
        GSolveMode::Vtx => {
            let pts = conic_vertices(kind, os.conic.params);
            let idx = st.pt_idx.min(pts.len().saturating_sub(1));
            for (i, &(vx, vy)) in pts.iter().enumerate() {
                if i != idx {
                    draw_secondary_marker(c, vp.map_x(vx), vp.map_y(vy), CASIO_BLUE, clip);
                }
            }
            if let Some(&(vx, vy)) = pts.get(idx) {
                let tag = match (pts.len(), idx) {
                    (1, _) => "V",
                    (_, 0) => "V1",
                    (_, 1) => "V2",
                    (_, 2) => "V3",
                    _ => "V4",
                };
                draw_active_marker(c, vp.map_x(vx), vp.map_y(vy), CASIO_BLUE, tag, clip);
                let xs = fmt_coord(vx, fmt);
                let ys = fmt_coord(vy, fmt);
                let left = if pts.len() == 1 {
                    format!("Vertex  X={xs}  Y={ys}")
                } else {
                    format!("Vertex{}  X={xs}  Y={ys}", idx + 1)
                };
                let right = match kind {
                    0 => format!("Sym:X={}", fmt_compact(h, fmt)),
                    1 => format!("R={}  {}/{} ◀▶", fmt_compact(a, fmt), idx + 1, pts.len()),
                    _ if pts.len() > 1 => format!("{}/{} ◀▶", idx + 1, pts.len()),
                    _ => String::new(),
                };
                draw_coord_bar(c, CASIO_BLUE, &left, &right, None);
            }
        }
        GSolveMode::Ctr => {
            let tag = if kind == 0 { "V" } else { "C" };
            draw_active_marker(c, vp.map_x(h), vp.map_y(k), CASIO_BLUE_DARK, tag, clip);
            let hs = fmt_coord(h, fmt);
            let ks = fmt_coord(k, fmt);
            match kind {
                0 => {
                    let left = format!("No Center  Sym:X={hs}");
                    let right = format!("Vtx({hs},{ks})");
                    draw_coord_bar(c, CASIO_BLUE_DARK, &left, &right, None);
                }
                1 => {
                    let left = format!("Center  X={hs}  Y={ks}");
                    let right = format!("Radius R={}", fmt_compact(a, fmt));
                    draw_coord_bar(c, CASIO_BLUE_DARK, &left, &right, None);
                }
                2 => {
                    let left = format!("Center  X={hs}  Y={ks}");
                    let right = format!("A={} B={}", fmt_compact(a, fmt), fmt_compact(b, fmt));
                    draw_coord_bar(c, CASIO_BLUE_DARK, &left, &right, None);
                }
                _ => {
                    let left = format!("Center  X={hs}  Y={ks}");
                    let right = format!("Asym:±{}", fmt_compact(b / a, fmt));
                    draw_coord_bar(c, CASIO_BLUE_DARK, &left, &right, None);
                }
            }
        }
        GSolveMode::Ecc => {
            // Plot both focus/foci and center/vertex to visualize eccentricity geometry
            let foci = conic_foci(kind, os.conic.params);
            draw_active_marker(c, vp.map_x(h), vp.map_y(k), CASIO_BLUE, if kind == 0 { "V" } else { "C" }, clip);
            for (i, &(fx, fy)) in foci.iter().enumerate() {
                if (fx - h).abs() > 1e-6 || (fy - k).abs() > 1e-6 {
                    let tag = if foci.len() > 1 { if i == 0 { "F1" } else { "F2" } } else { "F" };
                    draw_active_marker(c, vp.map_x(fx), vp.map_y(fy), CASIO_RED, tag, clip);
                }
            }
            let e = conic_eccentricity(kind, os.conic.params);
            match kind {
                0 => {
                    let p = 1.0 / (4.0 * a);
                    let left = format!("Eccentricity  e=1   p={}", fmt_coord(p, fmt));
                    let exact = if os.setup.math_io {
                        exact_real_math(p, os.setup.mixed_frac).filter(|s| has_math_frac(s))
                    } else {
                        None
                    };
                    draw_coord_bar(c, CASIO_BLUE_DARK, &left, "", exact.as_deref());
                }
                1 => {
                    let left = format!("Eccentricity  e=0   Radius R={}", fmt_coord(a, fmt));
                    let exact = if os.setup.math_io {
                        exact_real_math(a, os.setup.mixed_frac).filter(|s| has_math_frac(s))
                    } else {
                        None
                    };
                    draw_coord_bar(c, CASIO_BLUE_DARK, &left, "", exact.as_deref());
                }
                _ => {
                    let es = fmt_coord(e, fmt);
                    let left = format!("Eccentricity  e={es}");
                    let exact_raw = if os.setup.math_io {
                        exact_real_math(e, os.setup.mixed_frac)
                    } else {
                        None
                    };
                    let stacked = exact_raw.as_deref().filter(|s| has_math_frac(s));
                    let inline_r = match (&exact_raw, stacked) {
                        (Some(s), None) if s != &es => format!("={s}"),
                        _ => String::new(),
                    };
                    draw_coord_bar(c, CASIO_BLUE_DARK, &left, &inline_r, stacked);
                }
            }
        }
        GSolveMode::None => {}
    }
}

fn draw_active_marker(c: &mut Canvas, fx: f64, fy: f64, color: Rgba, label: &str, clip: ClipRect) {
    if !fx.is_finite() || !fy.is_finite() {
        return;
    }
    let (px, py) = (fx.round() as i32, fy.round() as i32);
    if px < clip.x0 - 8 || px >= clip.x1 + 8 || py < clip.y0 - 8 || py >= clip.y1 + 8 {
        return;
    }
    // Crisp crosshair
    c.draw_line_clipped(px - 7, py, px + 7, py, color, clip);
    c.draw_line_clipped(px, py - 7, px, py + 7, color, clip);
    // White halo + vivid core dot so marker pops cleanly even directly on top of the curve
    if px >= clip.x0 + 4 && px < clip.x1 - 4 && py >= clip.y0 + 4 && py < clip.y1 - 4 {
        c.fill_circle(px, py, 4, WHITE);
        c.fill_circle(px, py, 3, color);
    }
    // Compact label badge near marker, kept inside safe plot area above coordinate bar
    if !label.is_empty() && px >= 4 && px <= 376 && py >= BODY_Y + 6 && py <= SOFTKEY_Y - 30 {
        let lw = Canvas::measure_text(label, 1) + 4;
        let bx = if px + 7 + lw < 380 { px + 7 } else { (px - 7 - lw).max(2) };
        let by = if py - 14 >= BODY_Y + 18 { py - 14 } else { (py + 6).min(SOFTKEY_Y - 38) };
        c.fill_rect(bx, by, lw, 11, [255, 255, 255, 238]);
        c.stroke_rect(bx, by, lw, 11, color);
        c.draw_text(bx + 2, by + 2, label, color, 1);
    }
}

fn draw_secondary_marker(c: &mut Canvas, fx: f64, fy: f64, color: Rgba, clip: ClipRect) {
    if !fx.is_finite() || !fy.is_finite() {
        return;
    }
    let (px, py) = (fx.round() as i32, fy.round() as i32);
    if px >= clip.x0 + 3 && px < clip.x1 - 3 && py >= clip.y0 + 3 && py < clip.y1 - 3 {
        c.fill_circle(px, py, 3, WHITE);
        c.fill_circle(px, py, 2, color);
    }
}

fn draw_coord_bar(c: &mut Canvas, accent: Rgba, left: &str, right: &str, stacked_right: Option<&str>) {
    let h = if stacked_right.is_some() { 27 } else { 20 };
    let y = SOFTKEY_Y - h;
    c.fill_rect(0, y, 384, h, [255, 255, 255, 248]);
    c.fill_rect(0, y, 384, 1, SOFTKEY_BORDER);
    c.fill_rect(0, y + 1, 3, h - 1, accent);

    let text_y = y + (h - 7) / 2;
    let right_reserved = if stacked_right.is_some() {
        66
    } else if !right.is_empty() {
        Canvas::measure_text(right, 1) + 14
    } else {
        8
    };
    let max_left_chars = ((384 - 10 - right_reserved).max(40) / 7) as usize;
    let clipped_left = truncate_chars(left, max_left_chars);
    c.draw_text(8, text_y, &clipped_left, CASIO_BLUE_DARK, 1);

    if let Some(math_s) = stacked_right {
        draw_math_right(c, 378, y + h / 2 + 1, math_s, 1, accent);
    } else if !right.is_empty() {
        if right.contains('√') {
            draw_math_right(c, 378, text_y + 4, right, 1, accent);
        } else {
            c.draw_text_right(378, text_y, right, accent, 1);
        }
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        s.chars().take(max_chars).collect()
    }
}

fn exact_pair_hint(x: f64, y: f64, math_io: bool) -> Option<String> {
    if !math_io {
        return None;
    }
    let sx = exact_inline(x)?;
    let sy = exact_inline(y)?;
    if sx.contains('√') || sx.contains('/') || sy.contains('√') || sy.contains('/') {
        let pair = format!("({sx},{sy})");
        if pair.chars().count() <= 13 {
            return Some(pair);
        }
    }
    None
}

fn exact_inline(v: f64) -> Option<String> {
    let raw = exact_real_math(v, false)?;
    if !raw.contains('⟦') {
        return Some(raw);
    }
    // Convert `⟦num⟨den⟧` into compact inline `num/den`
    let mut out = String::new();
    for ch in raw.chars() {
        match ch {
            '⟦' | '⟧' => {}
            '⟨' => out.push('/'),
            '⟩' => out.push(' '),
            _ => out.push(ch),
        }
    }
    Some(out)
}

fn fmt_coord(v: f64, fmt: DisplayFormat) -> String {
    let s = format_f64(v, fmt);
    if s.chars().count() <= 9 {
        return s;
    }
    let v = if v.abs() < 1e-12 { 0.0 } else { v };
    let compact = format!("{:.5}", v);
    let trimmed = compact.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" { "0".into() } else { trimmed.into() }
}

fn fmt_compact(v: f64, fmt: DisplayFormat) -> String {
    let s = format_f64(v, fmt);
    if s.chars().count() <= 6 {
        return s;
    }
    let v = if v.abs() < 1e-12 { 0.0 } else { v };
    let compact = format!("{:.3}", v);
    let trimmed = compact.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" { "0".into() } else { trimmed.into() }
}

fn fmt_tick(v: f64) -> String {
    let v = if v.abs() < 1e-9 { 0.0 } else { v };
    let s = format!("{:.3}", v);
    let t = s.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" { "0".into() } else { t.into() }
}

fn fmt_shifted_var(var: char, shift: f64, fmt: DisplayFormat) -> String {
    if shift.abs() < 1e-9 {
        format!("{var}²")
    } else if shift > 0.0 {
        format!("({var}-{})²", fmt_compact(shift, fmt))
    } else {
        format!("({var}+{})²", fmt_compact(-shift, fmt))
    }
}

fn format_plot_equation(kind: usize, params: [f64; 4], fmt: DisplayFormat) -> String {
    let (a, b, h, k) = safe_params(kind, params);
    let xs = fmt_shifted_var('X', h, fmt);
    let ys = fmt_shifted_var('Y', k, fmt);
    match kind {
        0 => {
            let a_str = if (a - 1.0).abs() < 1e-9 {
                String::new()
            } else if (a + 1.0).abs() < 1e-9 {
                "-".into()
            } else {
                fmt_compact(a, fmt)
            };
            let k_str = if k.abs() < 1e-9 {
                String::new()
            } else if k > 0.0 {
                format!("+{}", fmt_compact(k, fmt))
            } else {
                format!("-{}", fmt_compact(-k, fmt))
            };
            format!("Y={a_str}{xs}{k_str}")
        }
        1 => format!("{xs}+{ys}={}²", fmt_compact(a, fmt)),
        2 => format!("{xs}/{}²+{ys}/{}²=1", fmt_compact(a, fmt), fmt_compact(b, fmt)),
        _ => format!("{xs}/{}²-{ys}/{}²=1", fmt_compact(a, fmt), fmt_compact(b, fmt)),
    }
}

/// Liang-Barsky floating-point clipper so steep conic segments never overflow `i32` or waste Bresenham steps.
fn clip_segment_f64(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    clip: ClipRect,
) -> Option<(i32, i32, i32, i32)> {
    if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
        return None;
    }
    let (xmin, xmax) = (clip.x0 as f64, (clip.x1 - 1) as f64);
    let (ymin, ymax) = (clip.y0 as f64, (clip.y1 - 1) as f64);
    let (dx, dy) = (x1 - x0, y1 - y0);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);

    let checks = [
        (-dx, x0 - xmin),
        (dx, xmax - x0),
        (-dy, y0 - ymin),
        (dy, ymax - y0),
    ];
    for (p, q) in checks {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 { return None; }
                if r > t0 { t0 = r; }
            } else {
                if r < t0 { return None; }
                if r < t1 { t1 = r; }
            }
        }
    }
    Some((
        (x0 + t0 * dx).round() as i32,
        (y0 + t0 * dy).round() as i32,
        (x0 + t1 * dx).round() as i32,
        (y0 + t1 * dy).round() as i32,
    ))
}

fn draw_clipped_thick(c: &mut Canvas, x0: f64, y0: f64, x1: f64, y1: f64, color: Rgba, clip: ClipRect) {
    let Some((ix0, iy0, ix1, iy1)) = clip_segment_f64(x0, y0, x1, y1, clip) else { return };
    c.draw_line_clipped(ix0, iy0, ix1, iy1, color, clip);
    if (ix1 - ix0).abs() >= (iy1 - iy0).abs() {
        c.draw_line_clipped(ix0, iy0 + 1, ix1, iy1 + 1, color, clip);
    } else {
        c.draw_line_clipped(ix0 + 1, iy0, ix1 + 1, iy1, color, clip);
    }
}

fn draw_dashed_line(c: &mut Canvas, x0: f64, y0: f64, x1: f64, y1: f64, color: Rgba, clip: ClipRect) {
    let Some((ix0, iy0, ix1, iy1)) = clip_segment_f64(x0, y0, x1, y1, clip) else { return };
    let dx = (ix1 - ix0).abs();
    let dy = (iy1 - iy0).abs();
    let steps = dx.max(dy);
    if steps == 0 {
        c.set_pixel(ix0, iy0, color);
        return;
    }
    for i in 0..=steps {
        if (i % 6) < 3 {
            let t = i as f64 / steps as f64;
            let px = ix0 + ((ix1 - ix0) as f64 * t).round() as i32;
            let py = iy0 + ((iy1 - iy0) as f64 * t).round() as i32;
            if px >= clip.x0 && px < clip.x1 && py >= clip.y0 && py < clip.y1 {
                c.set_pixel(px, py, color);
            }
        }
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
    fn conic_math_foci_vertices_eccentricity_all_kinds() {
        // Parabola Y = -0.5(X - 1)^2 + 2 -> Vtx(1,2), Focus(1, 1.5), e = 1
        let p = [-0.5, 1.0, 1.0, 2.0];
        let pf = conic_foci(0, p);
        assert!((pf[0].0 - 1.0).abs() < 1e-9 && (pf[0].1 - 1.5).abs() < 1e-9);
        assert!((conic_eccentricity(0, p) - 1.0).abs() < 1e-9);

        // Circle (X+2)^2 + (Y-3)^2 = 4^2 -> e = 0, 4 cardinal vertices
        let circ = [4.0, 4.0, -2.0, 3.0];
        assert_eq!(conic_eccentricity(1, circ), 0.0);
        assert_eq!(conic_vertices(1, circ).len(), 4);

        // Vertical Ellipse A = 2, B = 5 -> foci at (0, +-sqrt(21)), e = sqrt(21)/5
        let ve = [2.0, 5.0, 0.0, 0.0];
        let ef = conic_foci(2, ve);
        assert_eq!(ef.len(), 2);
        assert!(ef[0].0.abs() < 1e-9 && (ef[0].1 + 21.0_f64.sqrt()).abs() < 1e-9);
        assert!((conic_eccentricity(2, ve) - 21.0_f64.sqrt() / 5.0).abs() < 1e-9);

        // Hyperbola A = 2, B = 1.5 -> c = 2.5, e = 1.25
        let hyp = [2.0, 1.5, 1.0, -1.0];
        let hf = conic_foci(3, hyp);
        assert!((hf[0].0 - (-1.5)).abs() < 1e-9 && (hf[1].0 - 3.5).abs() < 1e-9);
        assert!((conic_eccentricity(3, hyp) - 1.25).abs() < 1e-9);
    }

    #[test]
    fn conic_editor_negative_cursor_and_gsolve_flow() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Key9); // Open Conic Graphs [9]
        assert_eq!(os.conic.view, ConicView::Select);

        // Select Parabola -> Edit
        tap(&mut os, KeyId::Exe);
        assert_eq!(os.conic.view, ConicView::Edit);

        // Type negative A = -1.5 using NEG + cursor edit (-1.2 -> Left -> Del -> 5 -> -1.5)
        tap(&mut os, KeyId::Neg);
        tap(&mut os, KeyId::Key1);
        tap(&mut os, KeyId::Dot);
        tap(&mut os, KeyId::Key2);
        tap(&mut os, KeyId::Key5);
        tap(&mut os, KeyId::Left);
        tap(&mut os, KeyId::Del); // removes '2' -> "-1.5"
        assert_eq!(os.conic.edit.buf, "-1.5");
        tap(&mut os, KeyId::Exe);
        assert!((os.conic.params[0] - (-1.5)).abs() < 1e-9);
        assert_eq!(os.conic.row, 1); // advanced to H

        // Plot and exercise all 4 G-Solve softkeys
        tap(&mut os, KeyId::F6);
        assert_eq!(os.conic.view, ConicView::Plot);
        for fk in [KeyId::F1, KeyId::F2, KeyId::F3, KeyId::F4] {
            tap(&mut os, fk);
            assert!(os.framebuffer_rgba().iter().any(|&b| b != 255));
        }

        // Switch to Ellipse and verify Left/Right cycles between Focus1 and Focus2
        tap(&mut os, KeyId::F6); // back to Edit
        tap(&mut os, KeyId::Exit); // back to Select
        tap(&mut os, KeyId::Key3); // Ellipse
        tap(&mut os, KeyId::Exe); // Edit
        tap(&mut os, KeyId::F6); // Plot
        tap(&mut os, KeyId::F1); // FOCI
        let s0 = PlotState::decode(&os.conic.edit.buf);
        assert_eq!(s0.gsolve, GSolveMode::Foci);
        assert_eq!(s0.pt_idx, 0);
        tap(&mut os, KeyId::Right);
        let s1 = PlotState::decode(&os.conic.edit.buf);
        assert_eq!(s1.pt_idx, 1);
    }
}
