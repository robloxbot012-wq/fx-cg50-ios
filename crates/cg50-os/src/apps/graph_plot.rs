use sh7305_core::peripherals::lcd_r61524::{LCD_HEIGHT, LCD_WIDTH};

use crate::display::*;
use crate::math::{definite_integral, eval_with_x, format_f64, DisplayFormat};
use crate::os::app_states::GraphView;
use crate::os::Cg50Os;

use super::graph::{active_funcs, current_func, isct_pair};

const AXIS_COLOR: Rgba = [74, 84, 102, 255];
const GRID_DOT_LINE: Rgba = [212, 220, 234, 255];
const GRID_INTERSECT: Rgba = [164, 178, 198, 255];
const TICK_LABEL_COLOR: Rgba = [112, 122, 140, 255];

pub fn render_graph(os: &Cg50Os, c: &mut Canvas) {
    match os.graph.view {
        GraphView::FuncList => render_func_list(os, c),
        GraphView::VWin => render_vwin(os, c),
        _ => render_plot(os, c),
    }
}

fn blend_pixel(c: &mut Canvas, x: i32, y: i32, color: Rgba, alpha: f32) {
    if x < 0 || y < 0 || x >= LCD_WIDTH as i32 || y >= LCD_HEIGHT as i32 || alpha <= 0.0 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    let off = ((y as usize) * LCD_WIDTH + (x as usize)) * 4;
    let inv = 1.0 - a;
    c.pixels[off] = (color[0] as f32 * a + c.pixels[off] as f32 * inv).round() as u8;
    c.pixels[off + 1] = (color[1] as f32 * a + c.pixels[off + 1] as f32 * inv).round() as u8;
    c.pixels[off + 2] = (color[2] as f32 * a + c.pixels[off + 2] as f32 * inv).round() as u8;
    c.pixels[off + 3] = 255;
}

fn blend_rect(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, color: Rgba, alpha: f32) {
    if w <= 0 || h <= 0 || alpha <= 0.0 {
        return;
    }
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(LCD_WIDTH as i32);
    let y1 = (y + h).min(LCD_HEIGHT as i32);
    for py in y0..y1 {
        for px in x0..x1 {
            blend_pixel(c, px, py, color, alpha);
        }
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if max_chars <= 1 {
        return "▸".into();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('▸');
    out
}

fn draw_editable_text(
    c: &mut Canvas,
    x: i32,
    y: i32,
    max_w: i32,
    buf: &str,
    cursor: usize,
    text_color: Rgba,
    cursor_color: Rgba,
    right_align: bool,
) {
    let chars: Vec<char> = buf.chars().collect();
    let max_chars = ((max_w - 4) / 7).max(1) as usize;
    let cur = cursor.min(chars.len());
    let start = if chars.len() <= max_chars {
        0
    } else if cur < max_chars {
        0
    } else {
        (cur + 1).saturating_sub(max_chars)
    };
    let end = (start + max_chars).min(chars.len());
    let visible: String = chars[start..end].iter().collect();
    let vis_w = Canvas::measure_text(&visible, 1);
    let draw_x = if right_align {
        (x + max_w - vis_w - 3).max(x)
    } else {
        x
    };
    c.draw_text(draw_x, y, &visible, text_color, 1);
    let cur_offset = (cur.saturating_sub(start) as i32) * 7;
    let cx = (draw_x + cur_offset).min(x + max_w - 2);
    c.fill_rect(cx, y - 2, 2, 11, cursor_color);
}

fn draw_line_style_swatch(c: &mut Canvas, x: i32, y_mid: i32, color: Rgba) {
    // Authentic Casio fx-CG50 bracketed line-style swatch: [===]
    c.fill_rect(x, y_mid - 4, 1, 9, INK_MUTED);
    c.fill_rect(x, y_mid - 4, 2, 1, INK_MUTED);
    c.fill_rect(x, y_mid + 4, 2, 1, INK_MUTED);

    c.fill_rect(x + 2, y_mid - 1, 9, 2, color);

    c.fill_rect(x + 12, y_mid - 4, 1, 9, INK_MUTED);
    c.fill_rect(x + 11, y_mid - 4, 2, 1, INK_MUTED);
    c.fill_rect(x + 11, y_mid + 4, 2, 1, INK_MUTED);
}

fn render_func_list(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, "Graph Func ", BLACK, 1);
    c.draw_text(10 + Canvas::measure_text("Graph Func ", 1), BODY_Y + 6, ":Y=", CASIO_BLUE_DARK, 1);
    if os.graph.editing {
        c.fill_rect(334, BODY_Y + 3, 42, 14, CASIO_BLUE_DARK);
        c.draw_text_centered(355, BODY_Y + 6, "EDIT", WHITE, 1);
    }

    for i in 0..6 {
        let y = BODY_Y + 22 + (i as i32) * 24;
        let sel = i == os.graph.selected;
        let has_expr = !os.ctx.y_funcs[i].trim().is_empty();
        let is_active = os.graph.active[i] && has_expr;
        let col = GRAPH_COLORS[i];

        if sel {
            c.fill_rect(4, y, 376, 23, CASIO_BLUE_LIGHT);
            c.stroke_rect(4, y, 376, 23, CASIO_BLUE);
            c.fill_rect(4, y + 1, 3, 21, col);
        } else {
            c.fill_rect(4, y, 376, 23, WHITE);
            c.fill_rect(4, y + 23, 376, 1, GRID_LIGHT);
        }

        draw_line_style_swatch(c, 10, y + 11, col);
        c.draw_text(27, y + 8, &format!("Y{}", i + 1), col, 1);

        // Authentic Casio solid colored '=' badge for selected functions
        if is_active {
            c.fill_rect(44, y + 4, 14, 15, col);
            c.draw_text(48, y + 8, "=", WHITE, 1);
        } else {
            c.fill_rect(44, y + 4, 14, 15, WHITE);
            c.stroke_rect(44, y + 4, 14, 15, CARD_BORDER);
            c.draw_text(48, y + 8, "=", INK_MUTED, 1);
        }

        if sel && os.graph.editing {
            c.fill_rect(61, y + 2, 316, 19, WHITE);
            c.stroke_rect(61, y + 2, 316, 19, CASIO_BLUE);
            draw_editable_text(
                c,
                65,
                y + 8,
                308,
                &os.graph.edit.buf,
                os.graph.edit.cursor,
                BLACK,
                CASIO_BLUE,
                false,
            );
        } else if has_expr {
            let expr = truncate_chars(&os.ctx.y_funcs[i], 43);
            c.draw_text(64, y + 8, &expr, if is_active { BLACK } else { INK_MUTED }, 1);
        }
    }

    if os.graph.editing {
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("X"),
                SoftKey::action("x²"),
                SoftKey::action("√"),
                SoftKey::action("CLR"),
                None,
                SoftKey::selected("EXE"),
            ],
        );
    } else {
        draw_softkey_bar(
            c,
            &[
                SoftKey::action("SEL"),
                SoftKey::action("DEL"),
                SoftKey::action("V-WIN"),
                SoftKey::action("EDIT"),
                SoftKey::action("SET"),
                SoftKey::selected("DRAW"),
            ],
        );
    }
}

fn render_vwin(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    c.fill_rect(0, BODY_Y, 384, 20, ROW_ALT);
    c.fill_rect(0, BODY_Y + 20, 384, 1, CARD_BORDER);
    c.draw_text(10, BODY_Y + 6, "View Window", BLACK, 1);
    c.draw_text_right(374, BODY_Y + 6, os.setup.angle.label(), CASIO_BLUE_DARK, 1);

    let w = os.graph.vwin;
    let rows = [
        ("Xmin", w.xmin),
        ("Xmax", w.xmax),
        ("scale", w.xscale),
        ("Ymin", w.ymin),
        ("Ymax", w.ymax),
        ("scale", w.yscale),
    ];

    let table_y = BODY_Y + 23;
    let row_h = 21;
    c.stroke_rect(8, table_y, 368, row_h * 6 + 1, SOFTKEY_BORDER);

    for (i, (lbl, val)) in rows.iter().enumerate() {
        let y = table_y + (i as i32) * row_h;
        let sel = i == os.graph.vwin_row;
        let bg = if sel {
            CASIO_BLUE_DARK
        } else if i % 2 == 1 {
            ROW_ALT
        } else {
            WHITE
        };
        c.fill_rect(9, y + 1, 366, row_h - 1, bg);
        if i == 3 {
            c.fill_rect(8, y, 368, 1, SOFTKEY_BORDER);
        } else if i > 0 {
            c.fill_rect(9, y, 366, 1, GRID_LIGHT);
        }

        let lbl_col = if sel { WHITE } else { BLACK };
        c.draw_text(18, y + 7, lbl, lbl_col, 1);
        c.draw_text(98, y + 7, ":", if sel { WHITE } else { INK_MUTED }, 1);

        if sel && os.graph.vwin_editing {
            draw_editable_text(
                c,
                114,
                y + 7,
                254,
                &os.graph.vwin_edit.buf,
                os.graph.vwin_edit.cursor,
                SHIFT_YELLOW,
                SHIFT_YELLOW,
                true,
            );
        } else {
            let txt = format_f64(*val, os.setup.display_fmt);
            c.draw_text_right(368, y + 7, &txt, if sel { SHIFT_YELLOW } else { BLACK }, 1);
        }
    }

    // Authentic Casio pixel-dot resolution footer
    let xdot = (w.xmax - w.xmin).abs() / 383.0;
    let ydot = (w.ymax - w.ymin).abs() / ((BODY_H - 1) as f64);
    let foot_y = SOFTKEY_Y - 16;
    c.fill_rect(0, foot_y, 384, 16, ROW_ALT);
    c.fill_rect(0, foot_y, 384, 1, CARD_BORDER);
    c.draw_text(
        10,
        foot_y + 4,
        &format!("Xdot:{}", format_compact(xdot)),
        INK_MUTED,
        1,
    );
    c.draw_text_right(
        374,
        foot_y + 4,
        &format!("Ydot:{}", format_compact(ydot)),
        INK_MUTED,
        1,
    );

    draw_softkey_bar(
        c,
        &[
            SoftKey::action("INIT"),
            SoftKey::action("TRIG"),
            SoftKey::action("STD"),
            SoftKey::action("EDIT"),
            SoftKey::action("SQR"),
            SoftKey::selected("DRAW"),
        ],
    );
}

fn visual_step(scale: f64, span: f64, max_lines: f64) -> f64 {
    let mut step = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        (span / 8.0).max(1e-4)
    };
    let mut guard = 0;
    while span / step > max_lines && guard < 24 {
        step *= 2.0;
        guard += 1;
    }
    step
}

fn format_compact(v: f64) -> String {
    if !v.is_finite() {
        return "ERR".into();
    }
    let v = if v.abs() < 1e-11 { 0.0 } else { v };
    if v != 0.0 && (v.abs() >= 1e6 || v.abs() < 1e-3) {
        let s = format!("{:.3e}", v);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = m.trim_end_matches('0').trim_end_matches('.');
        format!("{}e{}", m, e)
    } else {
        let s = format!("{:.4}", v);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0".into() } else { s.into() }
    }
}

fn format_tick_num(v: f64) -> String {
    let v = if v.abs() < 1e-9 { 0.0 } else { v };
    if v.abs() >= 1e5 || (v != 0.0 && v.abs() < 1e-2) {
        return format_compact(v);
    }
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn format_coord(v: f64, fmt: DisplayFormat, max_chars: usize) -> String {
    let full = format_f64(v, fmt);
    if full.chars().count() <= max_chars {
        return full;
    }
    let v = if v.abs() < 1e-13 { 0.0 } else { v };
    if !v.is_finite() {
        return "ERR".into();
    }
    if v != 0.0 && (v.abs() >= 1e8 || v.abs() < 1e-3) {
        let s = format!("{:.4e}", v);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = m.trim_end_matches('0').trim_end_matches('.');
        format!("{}×10^{}", m, e)
    } else {
        for prec in (1..=6).rev() {
            let s = format!("{:.*}", prec, v);
            let s = s.trim_end_matches('0').trim_end_matches('.');
            let s = if s == "-0" { "0" } else { s };
            if s.chars().count() <= max_chars {
                return s.into();
            }
        }
        truncate_chars(&full, max_chars)
    }
}

fn clip_segment_f64(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    xmin: f64,
    ymin: f64,
    xmax: f64,
    ymax: f64,
) -> Option<(f64, f64, f64, f64)> {
    // Liang-Barsky floating-point segment clipping
    let dx = x1 - x0;
    let dy = y1 - y0;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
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
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    Some((x0 + t0 * dx, y0 + t0 * dy, x0 + t1 * dx, y0 + t1 * dy))
}

fn splat_aa_segment(
    cov: &mut [u8],
    pw: i32,
    ph: i32,
    py0: i32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    half_width: f64,
) {
    let Some((cx0, cy0, cx1, cy1)) = clip_segment_f64(
        x0,
        y0,
        x1,
        y1,
        -1.0,
        py0 as f64 - 1.0,
        pw as f64,
        (py0 + ph) as f64,
    ) else {
        return;
    };

    let min_x = (cx0.min(cx1).floor() as i32 - 2).max(0);
    let max_x = (cx0.max(cx1).ceil() as i32 + 2).min(pw - 1);
    let min_y = (cy0.min(cy1).floor() as i32 - 2).max(py0);
    let max_y = (cy0.max(cy1).ceil() as i32 + 2).min(py0 + ph - 1);

    let vx = cx1 - cx0;
    let vy = cy1 - cy0;
    let len2 = vx * vx + vy * vy;
    let feather = 0.85_f64;

    for py in min_y..=max_y {
        let row = ((py - py0) as usize) * (pw as usize);
        let fy = py as f64;
        for px in min_x..=max_x {
            let fx = px as f64;
            let dist = if len2 < 1e-9 {
                ((fx - cx0).powi(2) + (fy - cy0).powi(2)).sqrt()
            } else {
                let t = (((fx - cx0) * vx + (fy - cy0) * vy) / len2).clamp(0.0, 1.0);
                let proj_x = cx0 + t * vx;
                let proj_y = cy0 + t * vy;
                ((fx - proj_x).powi(2) + (fy - proj_y).powi(2)).sqrt()
            };
            let a = ((half_width + 0.5 - dist) / feather).clamp(0.0, 1.0);
            if a > 0.0 {
                let q = (a * 255.0).round() as u8;
                let idx = row + (px as usize);
                if q > cov[idx] {
                    cov[idx] = q;
                }
            }
        }
    }
}

fn composite_coverage(c: &mut Canvas, cov: &[u8], pw: i32, ph: i32, py0: i32, color: Rgba) {
    for ry in 0..ph {
        let row = (ry as usize) * (pw as usize);
        let py = py0 + ry;
        for px in 0..pw {
            let q = cov[row + px as usize];
            if q == 255 {
                c.set_pixel(px, py, color);
            } else if q > 0 {
                blend_pixel(c, px, py, color, q as f32 / 255.0);
            }
        }
    }
}

fn active_integral(os: &Cg50Os) -> Option<(f64, f64, f64)> {
    if let Some(ir) = os.graph.integral_range {
        return Some(ir);
    }
    if os.graph.view == GraphView::GSolveRes && os.graph.gsolve_label == "∫dx" {
        if let Some(&(a, b)) = os.graph.gsolve_pts.get(os.graph.gsolve_idx) {
            let fi = current_func(os);
            if let Ok(area) = definite_integral(&os.ctx.y_funcs[fi], a, b, &os.ctx) {
                if area.is_finite() {
                    return Some((a, b, area));
                }
            }
        }
    }
    None
}

fn render_plot(os: &Cg50Os, c: &mut Canvas) {
    let (px0, py0, pw, ph) = (0, BODY_Y, 384, BODY_H);
    c.fill_rect(px0, py0, pw, ph, WHITE);

    let mut w = os.graph.vwin;
    if !(w.xmax > w.xmin && w.xmin.is_finite() && w.xmax.is_finite()) {
        w.xmin = -6.3;
        w.xmax = 6.3;
    }
    if !(w.ymax > w.ymin && w.ymin.is_finite() && w.ymax.is_finite()) {
        w.ymin = -3.1;
        w.ymax = 3.1;
    }

    let x_span = w.xmax - w.xmin;
    let y_span = w.ymax - w.ymin;
    let map_xf = |x: f64| -> f64 { px0 as f64 + ((x - w.xmin) / x_span) * ((pw - 1) as f64) };
    let map_yf = |y: f64| -> f64 {
        (py0 + ph - 1) as f64 - ((y - w.ymin) / y_span) * ((ph - 1) as f64)
    };
    let map_x = |x: f64| -> i32 { map_xf(x).round() as i32 };
    let map_y = |y: f64| -> i32 { map_yf(y).round() as i32 };

    let gx_step = visual_step(w.xscale, x_span, 24.0);
    let gy_step = visual_step(w.yscale, y_span, 14.0);
    let ox = map_x(0.0);
    let oy = map_y(0.0);

    // 1. Clean Casio dotted grid
    if os.setup.grid {
        let mut x_ticks = Vec::new();
        let mut kx = (w.xmin / gx_step).ceil() as i64;
        let kx_end = (w.xmax / gx_step).floor() as i64;
        while kx <= kx_end && x_ticks.len() < 40 {
            let sx = map_x((kx as f64) * gx_step);
            if sx >= px0 && sx < px0 + pw {
                x_ticks.push(sx);
                if !(os.setup.axes && sx == ox) {
                    let mut py = py0 + 1;
                    while py < py0 + ph {
                        c.set_pixel(sx, py, GRID_DOT_LINE);
                        py += 4;
                    }
                }
            }
            kx += 1;
        }

        let mut y_ticks = Vec::new();
        let mut ky = (w.ymin / gy_step).ceil() as i64;
        let ky_end = (w.ymax / gy_step).floor() as i64;
        while ky <= ky_end && y_ticks.len() < 32 {
            let sy = map_y((ky as f64) * gy_step);
            if sy >= py0 && sy < py0 + ph {
                y_ticks.push(sy);
                if !(os.setup.axes && sy == oy) {
                    let mut px = px0 + 1;
                    while px < px0 + pw {
                        c.set_pixel(px, sy, GRID_DOT_LINE);
                        px += 4;
                    }
                }
            }
            ky += 1;
        }

        // Crisp intersection dots
        for &sx in &x_ticks {
            for &sy in &y_ticks {
                if !(os.setup.axes && (sx == ox || sy == oy)) {
                    c.set_pixel(sx, sy, GRID_INTERSECT);
                }
            }
        }
    }

    // 2. Integral shaded area under curve (blended cleanly over grid!)
    let integral_opt = active_integral(os);
    if let Some((a, b, _)) = integral_opt {
        let fi = current_func(os);
        let col = GRAPH_COLORS[fi];
        let oy_clamped = oy.clamp(py0, py0 + ph - 1);
        let sx_lo = map_x(a.min(b)).clamp(px0, px0 + pw - 1);
        let sx_hi = map_x(a.max(b)).clamp(px0, px0 + pw - 1);
        for sx in sx_lo..=sx_hi {
            let x = w.xmin + ((sx - px0) as f64 / ((pw - 1) as f64)) * x_span;
            if let Ok(y) = eval_with_x(&os.ctx.y_funcs[fi], x, &os.ctx) {
                if y.is_finite() {
                    let sy = map_y(y).clamp(py0, py0 + ph - 1);
                    let top = sy.min(oy_clamped);
                    let bot = sy.max(oy_clamped);
                    for py in top..=bot {
                        blend_pixel(c, sx, py, col, 0.24);
                    }
                }
            }
        }
        // Vertical integral boundary lines at x = a and x = b
        for bx in [a, b] {
            let sx = map_x(bx);
            if sx >= px0 && sx < px0 + pw {
                if let Ok(y) = eval_with_x(&os.ctx.y_funcs[fi], bx, &os.ctx) {
                    if y.is_finite() {
                        let sy = map_y(y).clamp(py0, py0 + ph - 1);
                        let top = sy.min(oy_clamped);
                        let bot = sy.max(oy_clamped);
                        for py in top..=bot {
                            blend_pixel(c, sx, py, col, 0.78);
                        }
                    }
                }
            }
        }
    }

    // 3. Crisp Casio axes with tick marks, arrowheads & optional axis labels
    let top_hud_right = match os.graph.view {
        GraphView::Trace => {
            let fi = current_func(os);
            let expr = truncate_chars(&os.ctx.y_funcs[fi], 28);
            let w_tag = if active_funcs(os).len() > 1 { 22 } else { 0 };
            16 + Canvas::measure_text(&format!("Y{}={}", fi + 1, expr), 1) + w_tag
        }
        GraphView::GSolve => 200,
        GraphView::GSolveRes => {
            if os.graph.gsolve_label == "ISCT" {
                124
            } else {
                let fi = current_func(os);
                let expr = truncate_chars(&os.ctx.y_funcs[fi], 24);
                let w_tag = if os.graph.gsolve_pts.len() > 1 { 56 } else { 0 };
                16 + Canvas::measure_text(&format!("Y{}={}", fi + 1, expr), 1) + w_tag
            }
        }
        GraphView::Zoom => 52,
        GraphView::Sketch => 185,
        _ => 0,
    };
    let has_top_hud = top_hud_right > 0;
    let has_bot_hud = os.setup.coord
        && (matches!(os.graph.view, GraphView::Trace | GraphView::GSolveRes | GraphView::Zoom)
            || os.graph.tangent_x.is_some());

    if os.setup.axes {
        let x_vis = oy >= py0 && oy < py0 + ph;
        let y_vis = ox >= px0 && ox < px0 + pw;

        if x_vis {
            c.fill_rect(px0, oy, pw, 1, AXIS_COLOR);
            // Right arrow on +x
            for d in 1..=3 {
                if oy - d >= py0 {
                    c.set_pixel(px0 + pw - 1 - d, oy - d, AXIS_COLOR);
                }
                if oy + d < py0 + ph {
                    c.set_pixel(px0 + pw - 1 - d, oy + d, AXIS_COLOR);
                }
            }
            let mut kx = (w.xmin / gx_step).ceil() as i64;
            let kx_end = (w.xmax / gx_step).floor() as i64;
            let px_per_step = (gx_step / x_span) * ((pw - 1) as f64);
            let label_stride = ((46.0 / px_per_step.max(1.0)).ceil() as i64).max(1);
            let mut n = 0;
            while kx <= kx_end && n < 48 {
                if kx != 0 {
                    let gx = (kx as f64) * gx_step;
                    let sx = map_x(gx);
                    if sx > px0 + 2 && sx < px0 + pw - 5 {
                        let t0 = (oy - 2).max(py0);
                        let t1 = (oy + 2).min(py0 + ph - 1);
                        c.fill_rect(sx, t0, 1, t1 - t0 + 1, AXIS_COLOR);

                        if os.setup.labels && (kx % label_stride == 0) {
                            let lbl = format_tick_num(gx);
                            let lw = Canvas::measure_text(&lbl, 1);
                            let lx = sx - lw / 2;
                            let ly = if oy + 12 < (if has_bot_hud { SOFTKEY_Y - 19 } else { SOFTKEY_Y - 2 }) {
                                oy + 4
                            } else {
                                oy - 11
                            };
                            let avoid_origin = y_vis && (sx - ox).abs() < lw / 2 + 10;
                            let avoid_top = has_top_hud && ly < BODY_Y + 20 && lx < top_hud_right;
                            if lx >= px0 + 2
                                && lx + lw <= px0 + pw - 12
                                && ly >= py0 + 2
                                && !avoid_origin
                                && !avoid_top
                            {
                                c.draw_text(lx, ly, &lbl, TICK_LABEL_COLOR, 1);
                            }
                        }
                    }
                }
                kx += 1;
                n += 1;
            }
            if os.setup.labels {
                let ly = if oy - 10 >= py0 + 2 { oy - 10 } else { oy + 3 };
                c.draw_text(px0 + pw - 11, ly, "x", AXIS_COLOR, 1);
            }
        }

        if y_vis {
            c.fill_rect(ox, py0, 1, ph, AXIS_COLOR);
            // Top arrow on +y
            for d in 1..=3 {
                if ox - d >= px0 {
                    c.set_pixel(ox - d, py0 + d, AXIS_COLOR);
                }
                if ox + d < px0 + pw {
                    c.set_pixel(ox + d, py0 + d, AXIS_COLOR);
                }
            }
            let mut ky = (w.ymin / gy_step).ceil() as i64;
            let ky_end = (w.ymax / gy_step).floor() as i64;
            let py_per_step = (gy_step / y_span) * ((ph - 1) as f64);
            let label_stride = ((30.0 / py_per_step.max(1.0)).ceil() as i64).max(1);
            let mut n = 0;
            while ky <= ky_end && n < 36 {
                if ky != 0 {
                    let gy = (ky as f64) * gy_step;
                    let sy = map_y(gy);
                    if sy > py0 + 5 && sy < py0 + ph - 2 {
                        let t0 = (ox - 2).max(px0);
                        let t1 = (ox + 2).min(px0 + pw - 1);
                        c.fill_rect(t0, sy, t1 - t0 + 1, 1, AXIS_COLOR);

                        if os.setup.labels && (ky % label_stride == 0) {
                            let lbl = format_tick_num(gy);
                            let lw = Canvas::measure_text(&lbl, 1);
                            let ly = sy - 4;
                            let lx = if ox - 4 - lw >= px0 + 2 {
                                ox - 4 - lw
                            } else {
                                ox + 5
                            };
                            let avoid_origin = x_vis && (sy - oy).abs() < 12;
                            let avoid_top = has_top_hud && ly < BODY_Y + 20 && lx < top_hud_right;
                            let avoid_bot = has_bot_hud && ly + 8 >= SOFTKEY_Y - 18;
                            if ly >= py0 + 10
                                && ly + 8 < py0 + ph - 2
                                && !avoid_origin
                                && !avoid_top
                                && !avoid_bot
                            {
                                c.draw_text(lx, ly, &lbl, TICK_LABEL_COLOR, 1);
                            }
                        }
                    }
                }
                ky += 1;
                n += 1;
            }
            if os.setup.labels {
                let lx = if ox + 5 + 7 < px0 + pw { ox + 5 } else { ox - 10 };
                let avoid_top = has_top_hud && lx < top_hud_right;
                if !avoid_top {
                    c.draw_text(lx, py0 + 2, "y", AXIS_COLOR, 1);
                }
            }
        }

        if os.setup.labels && x_vis && y_vis {
            let (zx, zy) = (ox - 9, oy + 3);
            let avoid_top = has_top_hud && zy < BODY_Y + 20 && zx < 220;
            let avoid_bot = has_bot_hud && zy + 8 >= SOFTKEY_Y - 18;
            if zx >= px0 + 2 && zy + 8 < py0 + ph - 2 && !avoid_top && !avoid_bot {
                c.draw_text(zx, zy, "0", TICK_LABEL_COLOR, 1);
            }
        }
    }

    // 4. Anti-aliased crisp tangent line (Sketch -> Tang) using 4-point Richardson derivative
    let mut cov = vec![0u8; (pw * ph) as usize];
    let mut tangent_slope: Option<(f64, f64, f64)> = None;
    if let Some(tx) = os.graph.tangent_x {
        let fi = current_func(os);
        let h = (x_span * 1e-4).clamp(1e-5, 1e-3);
        if let (Ok(y0), Ok(yp1), Ok(ym1)) = (
            eval_with_x(&os.ctx.y_funcs[fi], tx, &os.ctx),
            eval_with_x(&os.ctx.y_funcs[fi], tx + h, &os.ctx),
            eval_with_x(&os.ctx.y_funcs[fi], tx - h, &os.ctx),
        ) {
            if y0.is_finite() && yp1.is_finite() && ym1.is_finite() {
                let m = match (
                    eval_with_x(&os.ctx.y_funcs[fi], tx + 2.0 * h, &os.ctx),
                    eval_with_x(&os.ctx.y_funcs[fi], tx - 2.0 * h, &os.ctx),
                ) {
                    (Ok(yp2), Ok(ym2)) if yp2.is_finite() && ym2.is_finite() => {
                        (8.0 * (yp1 - ym1) - (yp2 - ym2)) / (12.0 * h)
                    }
                    _ => (yp1 - ym1) / (2.0 * h),
                };
                if m.is_finite() {
                    let m = if m.abs() < 1e-10 { 0.0 } else { m };
                    tangent_slope = Some((tx, y0, m));
                    cov.fill(0);
                    let ya = y0 + m * (w.xmin - tx);
                    let yb = y0 + m * (w.xmax - tx);
                    splat_aa_segment(
                        &mut cov,
                        pw,
                        ph,
                        py0,
                        map_xf(w.xmin),
                        map_yf(ya),
                        map_xf(w.xmax),
                        map_yf(yb),
                        0.75,
                    );
                    composite_coverage(c, &cov, pw, ph, py0, CASIO_ORANGE);
                }
            }
        }
    }

    // 5. Anti-jagged smooth curves in GRAPH_COLORS with asymptote detection
    for i in 0..6 {
        if !os.graph.active[i] || os.ctx.y_funcs[i].trim().is_empty() {
            continue;
        }
        cov.fill(0);
        let expr = &os.ctx.y_funcs[i];
        let mut prev: Option<(f64, f64, f64, f64)> = None; // (x, y, sx, sy)
        for sx in 0..pw {
            let x = w.xmin + (sx as f64 / ((pw - 1) as f64)) * x_span;
            if let Ok(y) = eval_with_x(expr, x, &os.ctx) {
                if y.is_finite() && y.abs() < 1e7 {
                    let sy = map_yf(y);
                    let sxf = (px0 + sx) as f64;
                    if let Some((lx, ly, lsx, lsy)) = prev {
                        let jump = (sy - lsy).abs();
                        let mut connect = true;
                        if jump > (ph as f64) * 0.4 {
                            // Check midpoint to separate true steep curves from vertical asymptotes
                            let xm = 0.5 * (lx + x);
                            match eval_with_x(expr, xm, &os.ctx) {
                                Ok(ym) if ym.is_finite() => {
                                    let min_y = ly.min(y);
                                    let max_y = ly.max(y);
                                    let sign_flip = (ly > 0.0) != (y > 0.0);
                                    if sign_flip && (ym < min_y || ym > max_y || ym.abs() > ly.abs().max(y.abs()) * 1.5) {
                                        connect = false;
                                    } else if (ym - ly).abs() + (y - ym).abs() > (y - ly).abs() * 2.5 {
                                        connect = false;
                                    }
                                }
                                _ => connect = false,
                            }
                        }
                        if connect {
                            splat_aa_segment(&mut cov, pw, ph, py0, lsx, lsy, sxf, sy, 0.92);
                        }
                    }
                    prev = Some((x, y, sxf, sy));
                } else {
                    prev = None;
                }
            } else {
                prev = None;
            }
        }
        composite_coverage(c, &cov, pw, ph, py0, GRAPH_COLORS[i]);
    }

    // Tangent point dot over curve
    if let Some((tx, y0, _)) = tangent_slope {
        let (cx, cy) = (map_x(tx), map_y(y0));
        if cx >= px0 && cx < px0 + pw && cy >= py0 && cy < py0 + ph {
            c.fill_circle(cx, cy, 3, WHITE);
            c.fill_circle(cx, cy, 2, CASIO_ORANGE);
        }
    }

    render_plot_overlays(os, c, map_x, map_y, integral_opt, tangent_slope);
}

fn draw_crosshair_trace(c: &mut Canvas, cx: i32, cy: i32, color: Rgba) {
    let clip_y0 = BODY_Y;
    let clip_y1 = SOFTKEY_Y;
    // White halo for contrast over dark curves/axes
    for d in 2..=7 {
        for &(px, py) in &[
            (cx - d, cy - 1), (cx - d, cy + 1),
            (cx + d, cy - 1), (cx + d, cy + 1),
            (cx - 1, cy - d), (cx + 1, cy - d),
            (cx - 1, cy + d), (cx + 1, cy + d),
        ] {
            if px >= 0 && px < 384 && py >= clip_y0 && py < clip_y1 {
                c.set_pixel(px, py, WHITE);
            }
        }
    }
    // Crisp Casio '+' crosshair in curve color with open 3x3 center so curve shows through
    for d in 2..=7 {
        for &(px, py) in &[(cx - d, cy), (cx + d, cy), (cx, cy - d), (cx, cy + d)] {
            if px >= 0 && px < 384 && py >= clip_y0 && py < clip_y1 {
                c.set_pixel(px, py, color);
            }
        }
    }
    if cx >= 0 && cx < 384 && cy >= clip_y0 && cy < clip_y1 {
        c.set_pixel(cx, cy, color);
    }
}

fn draw_crosshair_gsolve(c: &mut Canvas, cx: i32, cy: i32, color: Rgba) {
    let clip_y0 = BODY_Y;
    let clip_y1 = SOFTKEY_Y;
    // White halo behind arms & reticle
    for d in 4..=9 {
        for &(px, py) in &[
            (cx - d, cy - 1), (cx - d, cy + 1),
            (cx + d, cy - 1), (cx + d, cy + 1),
            (cx - 1, cy - d), (cx + 1, cy - d),
            (cx - 1, cy + d), (cx + 1, cy + d),
        ] {
            if px >= 0 && px < 384 && py >= clip_y0 && py < clip_y1 {
                c.set_pixel(px, py, WHITE);
            }
        }
    }
    // Bold crosshair arms
    for d in 3..=9 {
        for &(px, py) in &[(cx - d, cy), (cx + d, cy), (cx, cy - d), (cx, cy + d)] {
            if px >= 0 && px < 384 && py >= clip_y0 && py < clip_y1 {
                c.set_pixel(px, py, color);
            }
        }
    }
    // 5x5 crisp reticle box with white interior & colored center pixel
    for dy in -2..=2 {
        for dx in -2..=2 {
            let (px, py) = (cx + dx, cy + dy);
            if px >= 0 && px < 384 && py >= clip_y0 && py < clip_y1 {
                if dx.abs() == 2 || dy.abs() == 2 {
                    c.set_pixel(px, py, color);
                } else if dx == 0 && dy == 0 {
                    c.set_pixel(px, py, color);
                } else {
                    c.set_pixel(px, py, WHITE);
                }
            }
        }
    }
}

fn draw_offscreen_indicator(c: &mut Canvas, cx: i32, cy: i32, color: Rgba) {
    let x = cx.clamp(6, 377);
    if cy < BODY_Y {
        c.draw_text(x - 3, BODY_Y + 2, "▲", color, 1);
    } else if cy >= SOFTKEY_Y - 17 {
        c.draw_text(x - 3, SOFTKEY_Y - 26, "▼", color, 1);
    }
}

fn draw_top_pill(c: &mut Canvas, accent: Rgba, prefix: &str, body: &str, right_tag: Option<&str>) {
    let pre_w = Canvas::measure_text(prefix, 1);
    let body_w = Canvas::measure_text(body, 1);
    let tag_w = right_tag.map(|t| Canvas::measure_text(t, 1) + 8).unwrap_or(0);
    let box_w = (12 + pre_w + body_w + tag_w).min(374);
    let x0 = 4;
    let y0 = BODY_Y + 3;
    blend_rect(c, x0, y0, box_w, 15, WHITE, 0.92);
    c.stroke_rect(x0, y0, box_w, 15, CARD_BORDER);
    c.fill_rect(x0, y0, 3, 15, accent);
    c.draw_text(x0 + 6, y0 + 4, prefix, accent, 1);
    c.draw_text(x0 + 6 + pre_w, y0 + 4, body, BLACK, 1);
    if let Some(tag) = right_tag {
        c.draw_text_right(x0 + box_w - 4, y0 + 4, tag, CASIO_BLUE_DARK, 1);
    }
}

fn draw_bottom_bar_bg(c: &mut Canvas, accent: Rgba) {
    let y0 = SOFTKEY_Y - 17;
    blend_rect(c, 0, y0, 384, 17, WHITE, 0.94);
    c.fill_rect(0, y0, 384, 1, accent);
}

fn draw_xy_readout(c: &mut Canvas, start_x: i32, x_val: f64, y_val: Option<f64>, fmt: DisplayFormat) {
    let y_txt_y = SOFTKEY_Y - 12;
    let avail = (380 - start_x).max(80);
    let max_num = (((avail / 2) - 20) / 7).clamp(6, 13) as usize;
    let xs = format_coord(x_val, fmt, max_num);
    c.draw_text(start_x, y_txt_y, "X=", INK_MUTED, 1);
    c.draw_text(start_x + 14, y_txt_y, &xs, BLACK, 1);
    let x_end = start_x + 14 + Canvas::measure_text(&xs, 1);
    let y_col_x = (start_x + avail / 2).max(x_end + 10).min(290);
    c.draw_text(y_col_x, y_txt_y, "Y=", INK_MUTED, 1);
    if let Some(yv) = y_val {
        let rem_chars = ((378 - (y_col_x + 14)) / 7).max(5) as usize;
        let ys = format_coord(yv, fmt, rem_chars);
        c.draw_text(y_col_x + 14, y_txt_y, &ys, BLACK, 1);
    } else {
        c.draw_text(y_col_x + 14, y_txt_y, "Undef", CASIO_RED, 1);
    }
}

fn render_plot_overlays<FX: Fn(f64) -> i32, FY: Fn(f64) -> i32>(
    os: &Cg50Os,
    c: &mut Canvas,
    map_x: FX,
    map_y: FY,
    integral_opt: Option<(f64, f64, f64)>,
    tangent_slope: Option<(f64, f64, f64)>,
) {
    let fi = current_func(os);
    let act = active_funcs(os);
    let multi_hint = if act.len() > 1 { Some("▲▼") } else { None };

    match os.graph.view {
        GraphView::Trace => {
            let expr = truncate_chars(&os.ctx.y_funcs[fi], 28);
            draw_top_pill(c, GRAPH_COLORS[fi], &format!("Y{}=", fi + 1), &expr, multi_hint);
            let ty_opt = eval_with_x(&os.ctx.y_funcs[fi], os.graph.trace_x, &os.ctx)
                .ok()
                .filter(|y| y.is_finite());
            if let Some(ty) = ty_opt {
                let (cx, cy) = (map_x(os.graph.trace_x), map_y(ty));
                if cy >= BODY_Y && cy < SOFTKEY_Y - 17 {
                    draw_crosshair_trace(c, cx, cy, GRAPH_COLORS[fi]);
                } else {
                    draw_offscreen_indicator(c, cx, cy, GRAPH_COLORS[fi]);
                }
            }
            if os.setup.coord {
                draw_bottom_bar_bg(c, CARD_BORDER);
                draw_xy_readout(c, 8, os.graph.trace_x, ty_opt, os.setup.display_fmt);
            }
        }
        GraphView::GSolve => {
            if !act.is_empty() {
                let expr = truncate_chars(&os.ctx.y_funcs[fi], 24);
                draw_top_pill(
                    c,
                    GRAPH_COLORS[fi],
                    &format!("Y{}=", fi + 1),
                    &expr,
                    if act.len() > 1 { Some("G-SLV ▲▼") } else { Some("G-SLV") },
                );
            } else {
                draw_top_pill(c, CASIO_RED, "G-SLV ", "No Active Graph", None);
            }
        }
        GraphView::GSolveRes => {
            let is_isct = os.graph.gsolve_label == "ISCT";
            let is_int = os.graph.gsolve_label == "∫dx";
            let idx_tag = if os.graph.gsolve_pts.len() > 1 {
                Some(format!(
                    "{}/{} ◀▶",
                    os.graph.gsolve_idx + 1,
                    os.graph.gsolve_pts.len()
                ))
            } else {
                None
            };

            if is_isct {
                if let Some((fa, fb)) = isct_pair(os) {
                    let y1s = format!("Y{}", fa + 1);
                    let y2s = format!("Y{}", fb + 1);
                    let tag = idx_tag.as_deref();
                    let w1 = Canvas::measure_text(&y1s, 1);
                    let weq = Canvas::measure_text("=", 1);
                    let w2 = Canvas::measure_text(&y2s, 1);
                    let tag_w = tag.map(|t| Canvas::measure_text(t, 1) + 8).unwrap_or(0);
                    let box_w = (12 + w1 + weq + w2 + tag_w).min(374);
                    let (x0, y0) = (4, BODY_Y + 3);
                    blend_rect(c, x0, y0, box_w, 15, WHITE, 0.92);
                    c.stroke_rect(x0, y0, box_w, 15, CARD_BORDER);
                    c.fill_rect(x0, y0, 3, 7, GRAPH_COLORS[fa]);
                    c.fill_rect(x0, y0 + 7, 3, 8, GRAPH_COLORS[fb]);
                    c.draw_text(x0 + 6, y0 + 4, &y1s, GRAPH_COLORS[fa], 1);
                    c.draw_text(x0 + 6 + w1, y0 + 4, "=", INK_MUTED, 1);
                    c.draw_text(x0 + 6 + w1 + weq, y0 + 4, &y2s, GRAPH_COLORS[fb], 1);
                    if let Some(t) = tag {
                        c.draw_text_right(x0 + box_w - 4, y0 + 4, t, CASIO_BLUE_DARK, 1);
                    }
                } else {
                    draw_top_pill(c, CASIO_RED, "ISCT ", "Need 2 Graphs", None);
                }
            } else if !act.is_empty() {
                let expr = truncate_chars(&os.ctx.y_funcs[fi], 24);
                draw_top_pill(
                    c,
                    GRAPH_COLORS[fi],
                    &format!("Y{}=", fi + 1),
                    &expr,
                    idx_tag.as_deref(),
                );
            }

            if is_int {
                if let Some((a, b, area)) = integral_opt {
                    // Mark integral endpoints on curve
                    for bx in [a, b] {
                        if let Ok(by) = eval_with_x(&os.ctx.y_funcs[fi], bx, &os.ctx) {
                            if by.is_finite() {
                                let (cx, cy) = (map_x(bx), map_y(by));
                                if cx >= 0 && cx < 384 && cy >= BODY_Y && cy < SOFTKEY_Y - 17 {
                                    c.fill_circle(cx, cy, 3, WHITE);
                                    c.fill_circle(cx, cy, 2, GRAPH_COLORS[fi]);
                                }
                            }
                        }
                    }
                    if os.setup.coord {
                        draw_bottom_bar_bg(c, CASIO_BLUE);
                        let by = SOFTKEY_Y - 15;
                        c.fill_rect(4, by, 28, 13, CASIO_BLUE_DARK);
                        c.draw_text_centered(18, by + 3, "∫dx", WHITE, 1);
                        let area_s = format_coord(area, os.setup.display_fmt, 12);
                        c.draw_text(38, SOFTKEY_Y - 12, &format!("={}", area_s), BLACK, 1);
                        let range_s = format!("[{}, {}]", format_compact(a), format_compact(b));
                        c.draw_text_right(378, SOFTKEY_Y - 12, &range_s, INK_MUTED, 1);
                    }
                } else if os.setup.coord {
                    draw_bottom_bar_bg(c, CASIO_RED);
                    c.draw_text(8, SOFTKEY_Y - 12, "∫dx: Not Found", CASIO_RED, 1);
                }
            } else if let Some(&(gx, gy)) = os.graph.gsolve_pts.get(os.graph.gsolve_idx) {
                let (cx, cy) = (map_x(gx), map_y(gy));
                if cy >= BODY_Y && cy < SOFTKEY_Y - 17 {
                    draw_crosshair_gsolve(c, cx, cy, CASIO_RED);
                } else {
                    draw_offscreen_indicator(c, cx, cy, CASIO_RED);
                }
                if os.setup.coord {
                    draw_bottom_bar_bg(c, CASIO_BLUE);
                    let lbl = &os.graph.gsolve_label;
                    let badge_w = (Canvas::measure_text(lbl, 1) + 8).max(34);
                    let by = SOFTKEY_Y - 15;
                    c.fill_rect(4, by, badge_w, 13, CASIO_BLUE_DARK);
                    c.draw_text_centered(4 + badge_w / 2, by + 3, lbl, WHITE, 1);
                    draw_xy_readout(c, 8 + badge_w, gx, Some(gy), os.setup.display_fmt);
                }
            } else if os.setup.coord {
                draw_bottom_bar_bg(c, CASIO_RED);
                let msg = if is_isct && act.len() < 2 {
                    "ISCT: Need 2 Active Graphs".to_string()
                } else {
                    format!("{}: Not Found", os.graph.gsolve_label)
                };
                c.draw_text(8, SOFTKEY_Y - 12, &msg, CASIO_RED, 1);
            }
        }
        GraphView::Zoom => {
            draw_top_pill(c, CASIO_BLUE_DARK, "ZOOM", "", None);
            if os.setup.coord {
                let w = os.graph.vwin;
                draw_bottom_bar_bg(c, CASIO_BLUE);
                let x_info = format!("X:[{}, {}]", format_compact(w.xmin), format_compact(w.xmax));
                let y_info = format!("Y:[{}, {}]", format_compact(w.ymin), format_compact(w.ymax));
                c.draw_text(8, SOFTKEY_Y - 12, &x_info, BLACK, 1);
                c.draw_text_right(376, SOFTKEY_Y - 12, &y_info, BLACK, 1);
            }
        }
        GraphView::Sketch => {
            let hint = if os.graph.tangent_x.is_some() {
                Some("◀▶")
            } else {
                multi_hint
            };
            let expr = if !act.is_empty() {
                format!("Y{}={}", fi + 1, truncate_chars(&os.ctx.y_funcs[fi], 22))
            } else {
                "No Graph".into()
            };
            draw_top_pill(c, CASIO_ORANGE, "SKTCH ", &expr, hint);
            if os.setup.coord {
                if let Some((tx, _, m)) = tangent_slope {
                    draw_bottom_bar_bg(c, CASIO_ORANGE);
                    let msg = format!(
                        "Tang X={}  dy/dx={}",
                        format_coord(tx, os.setup.display_fmt, 9),
                        format_coord(m, os.setup.display_fmt, 10)
                    );
                    c.draw_text(8, SOFTKEY_Y - 12, &msg, BLACK, 1);
                }
            }
        }
        _ => {
            if let Some((tx, _, m)) = tangent_slope {
                if os.setup.coord {
                    draw_bottom_bar_bg(c, CASIO_ORANGE);
                    let msg = format!(
                        "Tang X={}  dy/dx={}",
                        format_coord(tx, os.setup.display_fmt, 9),
                        format_coord(m, os.setup.display_fmt, 10)
                    );
                    c.draw_text(8, SOFTKEY_Y - 12, &msg, BLACK, 1);
                }
            }
        }
    }

    let sk = match os.graph.view {
        GraphView::Zoom => [
            SoftKey::action("SQR"),
            SoftKey::action("STD"),
            SoftKey::action("IN"),
            SoftKey::action("OUT"),
            SoftKey::action("AUTO"),
            SoftKey::action("ORIG"),
        ],
        GraphView::Sketch => [
            SoftKey::action("Cls"),
            SoftKey::action("Tang"),
            None,
            None,
            None,
            SoftKey::action("EXIT"),
        ],
        GraphView::GSolve => [
            SoftKey::action("ROOT"),
            SoftKey::action("MAX"),
            SoftKey::action("MIN"),
            SoftKey::action("Y-ICPT"),
            SoftKey::action("ISCT"),
            SoftKey::action("∫dx"),
        ],
        GraphView::Trace => [
            SoftKey::selected("TRACE"),
            SoftKey::folder("ZOOM"),
            SoftKey::action("V-WIN"),
            SoftKey::folder("SKTCH"),
            SoftKey::folder("G-SLV"),
            SoftKey::action("G↔T"),
        ],
        GraphView::GSolveRes => [
            SoftKey::action("TRACE"),
            SoftKey::folder("ZOOM"),
            SoftKey::action("V-WIN"),
            SoftKey::folder("SKTCH"),
            SoftKey::selected("G-SLV"),
            SoftKey::action("G↔T"),
        ],
        _ => [
            SoftKey::action("TRACE"),
            SoftKey::folder("ZOOM"),
            SoftKey::action("V-WIN"),
            SoftKey::folder("SKTCH"),
            SoftKey::folder("G-SLV"),
            SoftKey::action("G↔T"),
        ],
    };
    draw_softkey_bar(c, &sk);
}
