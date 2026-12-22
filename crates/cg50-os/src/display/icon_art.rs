use super::canvas::{Canvas, ClipRect};
use super::icons::AppId;
use super::palette::*;

fn put_clipped(c: &mut Canvas, x: i32, y: i32, col: Rgba, clip: ClipRect) {
    if x >= clip.x0 && x < clip.x1 && y >= clip.y0 && y < clip.y1 {
        c.set_pixel(x, y, col);
    }
}

fn fill_clipped(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, col: Rgba, clip: ClipRect) {
    let x0 = x.max(clip.x0);
    let y0 = y.max(clip.y0);
    let x1 = (x + w).min(clip.x1);
    let y1 = (y + h).min(clip.y1);
    if x1 > x0 && y1 > y0 {
        c.fill_rect(x0, y0, x1 - x0, y1 - y0, col);
    }
}

fn draw_3d_key(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, top: Rgba, bot: Rgba, border: Rgba, shine: Rgba) {
    c.fill_vgradient(x + 1, y + 1, w - 2, h - 2, top, bot);
    c.stroke_rect(x, y, w, h, border);
    c.fill_rect(x + 1, y + 1, w - 2, 1, shine);
}

fn draw_3d_bar(c: &mut Canvas, x: i32, base_y: i32, w: i32, h: i32, lit: Rgba, mid: Rgba, dark: Rgba) {
    let y = base_y - h;
    c.fill_rect(x, y, w, h, mid);
    c.fill_rect(x + 1, y + 1, 2, (h - 2).max(1), lit);
    c.fill_rect(x + w - 2, y + 1, 1, (h - 1).max(1), dark);
    c.stroke_rect(x, y, w, h, dark);
}

fn draw_thick_line(c: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, col: Rgba, clip: ClipRect) {
    c.draw_line_clipped(x0, y0, x1, y1, col, clip);
    c.draw_line_clipped(x0, y0 + 1, x1, y1 + 1, col, clip);
}

fn draw_gear(
    c: &mut Canvas,
    cx: i32,
    cy: i32,
    r_outer: f64,
    r_root: f64,
    r_hole: f64,
    teeth: i32,
    phase: f64,
    top_col: Rgba,
    bot_col: Rgba,
    rim_col: Rgba,
    clip: ClipRect,
) {
    let rad = r_outer.ceil() as i32 + 1;
    let inv_h = 1.0 / (2.0 * r_outer).max(1.0);
    for dy in -rad..=rad {
        for dx in -rad..=rad {
            let dist = ((dx * dx + dy * dy) as f64).sqrt();
            let ang = (dy as f64).atan2(dx as f64) + phase;
            let wave = (ang * (teeth as f64)).cos();
            let r_edge = if wave > 0.18 { r_outer } else { r_root };
            if dist <= r_edge + 0.5 && dist >= r_hole - 0.5 {
                let is_border = dist > r_edge - 0.85 || dist < r_hole + 0.85;
                let col = if is_border {
                    rim_col
                } else {
                    let t = ((dy as f64 + r_outer) * inv_h).clamp(0.0, 1.0);
                    let lerp = |a: u8, b: u8| -> u8 { ((a as f64) * (1.0 - t) + (b as f64) * t) as u8 };
                    [lerp(top_col[0], bot_col[0]), lerp(top_col[1], bot_col[1]), lerp(top_col[2], bot_col[2]), 255]
                };
                put_clipped(c, cx + dx, cy + dy, col, clip);
            }
        }
    }
}

fn draw_mini_5x5(c: &mut Canvas, x: i32, y: i32, rows: [&[u8; 5]; 5], col: Rgba, clip: ClipRect) {
    for (ry, row) in rows.iter().enumerate() {
        for (rx, &b) in row.iter().enumerate() {
            if b != b'.' {
                put_clipped(c, x + rx as i32, y + ry as i32, col, clip);
            }
        }
    }
}

/// Renders rich 48x27 skeuomorphic Casio fx-CG50 PRIZM artwork inside the 50x29 viewport at `(ix, iy)`.
pub fn draw_art(c: &mut Canvas, app: AppId, ix: i32, iy: i32, clip: ClipRect) {
    match app {
        AppId::RunMatrix => {
            // Iconic Casio 2x2 glossy skeuomorphic operator keycaps (+, -, ×, ÷)
            c.fill_vgradient(ix + 1, iy + 1, 48, 27, [242, 246, 252, 255], [220, 229, 242, 255]);
            // Top-left: Blue '+'
            draw_3d_key(c, ix + 3, iy + 3, 21, 11, [64, 138, 240, 255], CASIO_BLUE_DARK, CASIO_BLUE_DEEP, CASIO_BLUE_GLOW);
            c.fill_rect(ix + 10, iy + 8, 7, 1, WHITE);
            c.fill_rect(ix + 13, iy + 5, 1, 7, WHITE);
            c.fill_rect(ix + 10, iy + 7, 7, 1, [224, 239, 255, 255]);
            c.fill_rect(ix + 12, iy + 5, 1, 7, [224, 239, 255, 255]);

            // Top-right: Red '−'
            draw_3d_key(c, ix + 26, iy + 3, 21, 11, [242, 82, 82, 255], [176, 24, 28, 255], [124, 16, 20, 255], [255, 164, 164, 255]);
            c.fill_rect(ix + 33, iy + 8, 7, 2, WHITE);

            // Bottom-left: Green '×'
            draw_3d_key(c, ix + 3, iy + 15, 21, 11, [54, 186, 86, 255], [16, 116, 44, 255], [12, 82, 32, 255], [148, 232, 166, 255]);
            for d in 0..5 {
                c.fill_rect(ix + 11 + d, iy + 18 + d, 2, 1, WHITE);
                c.fill_rect(ix + 15 - d, iy + 18 + d, 2, 1, WHITE);
            }

            // Bottom-right: Orange '÷'
            draw_3d_key(c, ix + 26, iy + 15, 21, 11, [250, 156, 44, 255], [192, 86, 10, 255], [138, 60, 8, 255], [255, 212, 134, 255]);
            c.fill_rect(ix + 33, iy + 20, 7, 2, WHITE);
            c.fill_rect(ix + 35, iy + 17, 2, 2, WHITE);
            c.fill_rect(ix + 35, iy + 23, 2, 2, WHITE);
        }

        AppId::Statistics => {
            // 3D glossy multi-color histogram bars + scatter/trend overlay on gridded chart
            c.fill_vgradient(ix + 1, iy + 1, 48, 27, WHITE, [238, 245, 255, 255]);
            for gy in [iy + 7, iy + 13, iy + 19] {
                c.fill_rect(ix + 5, gy, 41, 1, GRID_LIGHT);
            }
            // Axes
            c.fill_rect(ix + 4, iy + 3, 1, 22, AXIS_GRAY);
            c.fill_rect(ix + 4, iy + 24, 43, 1, AXIS_GRAY);
            // 4 vivid 3D bars
            draw_3d_bar(c, ix + 7, iy + 24, 8, 10, [104, 168, 255, 255], CASIO_BLUE, CASIO_BLUE_DARK);
            draw_3d_bar(c, ix + 17, iy + 24, 8, 18, [252, 126, 126, 255], CASIO_RED, [148, 20, 24, 255]);
            draw_3d_bar(c, ix + 27, iy + 24, 8, 13, [104, 212, 126, 255], CASIO_GREEN, [14, 98, 38, 255]);
            draw_3d_bar(c, ix + 37, iy + 24, 8, 20, [255, 184, 96, 255], CASIO_ORANGE, [164, 72, 10, 255]);
            // Crisp dark-navy trend polyline + golden data points
            let pts = [(ix + 11, iy + 12), (ix + 21, iy + 5), (ix + 31, iy + 9), (ix + 41, iy + 4)];
            for w in pts.windows(2) {
                c.draw_line_clipped(w[0].0, w[0].1, w[1].0, w[1].1, SOFTKEY_DARK, clip);
            }
            for &(px, py) in &pts {
                c.fill_rect(px - 1, py - 1, 3, 3, SOFTKEY_DARK);
                c.set_pixel(px, py, SHIFT_YELLOW);
            }
        }

        AppId::EActivity => {
            // Skeuomorphic spiral notepad + diagonal yellow/orange pencil
            c.fill_vgradient(ix + 1, iy + 1, 48, 27, [230, 238, 250, 255], [210, 222, 240, 255]);
            // Page drop shadow
            c.fill_rect(ix + 8, iy + 4, 29, 23, [168, 180, 200, 255]);
            // Cream-yellow lined notebook sheet
            c.fill_vgradient(ix + 6, iy + 2, 29, 23, [255, 252, 224, 255], [250, 236, 168, 255]);
            c.stroke_rect(ix + 6, iy + 2, 29, 23, [186, 144, 58, 255]);
            // Left red margin & spiral binding rings
            c.fill_rect(ix + 11, iy + 3, 1, 21, [238, 152, 146, 255]);
            for ry in [iy + 5, iy + 10, iy + 15, iy + 20] {
                c.fill_rect(ix + 4, ry, 4, 2, SOFTKEY_DARK);
                c.set_pixel(ix + 5, ry, WHITE);
            }
            // Ruled lines & math/text strokes
            for (ly, len, col) in [
                (iy + 6, 18, CASIO_BLUE_DARK),
                (iy + 11, 15, BLACK),
                (iy + 16, 17, CASIO_BLUE),
                (iy + 21, 12, INK_MUTED),
            ] {
                c.fill_rect(ix + 13, ly + 2, 20, 1, [232, 220, 166, 255]);
                c.fill_rect(ix + 13, ly, len, 2, col);
            }
            // Diagonal glossy pencil on right side
            for step in 0..14 {
                let px = ix + 44 - step;
                let py = iy + 6 + step;
                let (c_hi, c_lo) = if step < 3 {
                    ([246, 142, 152, 255], [208, 86, 102, 255]) // eraser
                } else if step < 5 {
                    ([226, 232, 240, 255], [142, 152, 168, 255]) // metal ferrule
                } else if step < 12 {
                    ([255, 214, 64, 255], CASIO_ORANGE) // yellow-orange shaft
                } else {
                    ([238, 210, 164, 255], SOFTKEY_DARK) // tip
                };
                put_clipped(c, px, py, c_hi, clip);
                put_clipped(c, px + 1, py, c_lo, clip);
                put_clipped(c, px, py + 1, c_lo, clip);
                put_clipped(c, px - 1, py, SOFTKEY_DARK, clip);
                put_clipped(c, px + 1, py + 1, SOFTKEY_DARK, clip);
            }
            put_clipped(c, ix + 29, iy + 21, BLACK, clip);
        }

        AppId::Spreadsheet => {
            // Iconic Casio green-header spreadsheet grid with active blue cell
            c.fill_rect(ix + 1, iy + 1, 48, 27, WHITE);
            let (gx, gy, gw, gh) = (ix + 3, iy + 3, 44, 23);
            // Green column header bar
            c.fill_vgradient(gx + 1, gy + 1, gw - 2, 6, [64, 192, 96, 255], CASIO_GREEN);
            // Row index strip on left
            c.fill_rect(gx + 1, gy + 7, 8, gh - 8, [224, 232, 244, 255]);
            // Alternating row band
            c.fill_rect(gx + 9, gy + 13, gw - 10, 5, ROW_ALT);
            // Grid lines
            for r in 0..4 {
                c.fill_rect(gx, gy + 7 + r * 5, gw, 1, CARD_BORDER);
            }
            for col in [gx + 9, gx + 21, gx + 33] {
                c.fill_rect(col, gy + 1, 1, gh - 2, CARD_BORDER);
            }
            // Tiny white ticks in green header for A B C
            for cx in [gx + 13, gx + 25, gx + 37] {
                c.fill_rect(cx, gy + 3, 4, 2, WHITE);
            }
            // Mini data ticks in cells
            c.fill_rect(gx + 12, gy + 9, 6, 2, BLACK);
            c.fill_rect(gx + 12, gy + 15, 7, 2, INK_MUTED);
            c.fill_rect(gx + 36, gy + 9, 5, 2, CASIO_GREEN);
            c.fill_rect(gx + 35, gy + 19, 6, 2, CASIO_BLUE_DARK);
            // Highlighted active Casio-blue cell (row 2, col B)
            c.fill_rect(gx + 22, gy + 13, 11, 5, CASIO_BLUE_LIGHT);
            c.stroke_rect(gx + 21, gy + 12, 13, 7, CASIO_BLUE);
            c.fill_rect(gx + 24, gy + 15, 7, 2, CASIO_BLUE_DARK);
            c.stroke_rect(gx, gy, gw, gh, [24, 108, 48, 255]);
        }

        AppId::Graph => {
            // Crisp Casio coordinate plane with dotted grid, axes+arrows, smooth blue sine & red parabola
            c.fill_rect(ix + 1, iy + 1, 48, 27, WHITE);
            // Subtle dot grid
            for gy in (iy + 4..iy + 26).step_by(5) {
                for gx in (ix + 5..ix + 47).step_by(6) {
                    c.set_pixel(gx, gy, [212, 222, 238, 255]);
                }
            }
            let (ox, oy) = (ix + 24, iy + 15);
            // Axes + arrows + tick marks
            c.fill_rect(ix + 3, oy, 44, 1, AXIS_GRAY);
            c.fill_rect(ox, iy + 2, 1, 25, AXIS_GRAY);
            c.set_pixel(ix + 45, oy - 1, AXIS_GRAY);
            c.set_pixel(ix + 45, oy + 1, AXIS_GRAY);
            c.set_pixel(ox - 1, iy + 3, AXIS_GRAY);
            c.set_pixel(ox + 1, iy + 3, AXIS_GRAY);
            for tx in [ox - 14, ox - 7, ox + 7, ox + 14] {
                c.fill_rect(tx, oy - 1, 1, 3, AXIS_GRAY);
            }
            // Smooth connected Casio Blue sine wave & Red upward parabola, tracking exact intersection
            let mut prev_b: Option<(i32, i32)> = None;
            let mut prev_r: Option<(i32, i32)> = None;
            let mut best_isct: (i32, i32, i32) = (ox + 6, oy + 5, 999);
            for dx in 0..=42 {
                let x = ix + 4 + dx;
                let t = ((dx as f64) / 42.0) * std::f64::consts::TAU * 1.15 - 0.4;
                let yb = oy - (t.sin() * 9.0).round() as i32;
                if let Some((px, py)) = prev_b {
                    draw_thick_line(c, px, py, x, yb, CASIO_BLUE, clip);
                }
                prev_b = Some((x, yb));

                let rx = x - ox;
                if (-17..=17).contains(&rx) {
                    let u = (rx as f64) / 14.0;
                    let yr = iy + 24 - (u * u * 16.0).round() as i32;
                    if let Some((px, py)) = prev_r {
                        draw_thick_line(c, px, py, x, yr, CASIO_RED, clip);
                    }
                    prev_r = Some((x, yr));
                    if rx > 0 {
                        let d = (yb - yr).abs();
                        if d < best_isct.2 {
                            best_isct = (x, (yb + yr) / 2, d);
                        }
                    }
                }
            }
            // Crisp golden highlight marker right on the true curve intersection
            c.fill_rect(best_isct.0 - 1, best_isct.1 - 1, 3, 3, SHIFT_YELLOW);
            c.stroke_rect(best_isct.0 - 2, best_isct.1 - 2, 5, 5, BLACK);
        }

        AppId::DynaGraph => {
            // Dynamic layered sweeping waves (cyan -> blue -> magenta) + orange play indicator
            c.fill_vgradient(ix + 1, iy + 1, 48, 27, [244, 250, 255, 255], [226, 240, 252, 255]);
            let oy = iy + 15;
            c.fill_rect(ix + 3, oy, 44, 1, [160, 176, 198, 255]);
            c.fill_rect(ix + 24, iy + 3, 1, 23, [160, 176, 198, 255]);

            let curves: [(f64, f64, Rgba, bool); 4] = [
                (3.5, 0.0, [112, 198, 230, 255], false),
                (6.2, 0.25, CASIO_CYAN, false),
                (8.8, 0.5, CASIO_BLUE, true),
                (11.2, 0.75, CASIO_MAGENTA, true),
            ];
            for &(amp, phase, col, thick) in &curves {
                let mut prev: Option<(i32, i32)> = None;
                for dx in 0..=42 {
                    let x = ix + 4 + dx;
                    let t = ((dx as f64) / 42.0) * std::f64::consts::TAU + phase;
                    let y = oy - (t.sin() * amp).round() as i32;
                    if let Some((px, py)) = prev {
                        if thick {
                            draw_thick_line(c, px, py, x, y, col, clip);
                        } else {
                            c.draw_line_clipped(px, py, x, y, col, clip);
                        }
                    }
                    prev = Some((x, y));
                }
            }
            // Glossy orange play triangle badge in upper-right
            for row in 0i32..7 {
                let w = 4 - (row - 3).abs();
                fill_clipped(c, ix + 41, iy + 3 + row, w, 1, CASIO_ORANGE, clip);
            }
            put_clipped(c, ix + 40, iy + 3, SOFTKEY_DARK, clip);
            put_clipped(c, ix + 40, iy + 9, SOFTKEY_DARK, clip);
        }

        AppId::Table => {
            // Crisp royal-blue-header X | Y numerical table (clearly distinct from green Spreadsheet)
            c.fill_rect(ix + 1, iy + 1, 48, 27, WHITE);
            let (tx, ty, tw, th) = (ix + 3, iy + 3, 44, 23);
            // Glossy Casio-blue header bar
            c.fill_vgradient(tx + 1, ty + 1, tw - 2, 7, CASIO_BLUE_SHEEN, CASIO_BLUE_DARK);
            // Crisp white 5x5 'X' and 'Y' column headers
            draw_mini_5x5(c, tx + 9, ty + 2, [b"#...#", b".#.#.", b"..#..", b".#.#.", b"#...#"], WHITE, clip);
            draw_mini_5x5(c, tx + 30, ty + 2, [b"#...#", b".#.#.", b"..#..", b"..#..", b"..#.."], WHITE, clip);
            // Data rows
            c.fill_rect(tx + 1, ty + 13, tw - 2, 5, CASIO_BLUE_LIGHT);
            c.fill_rect(tx + 1, ty + 8, tw - 2, 1, CASIO_BLUE_DARK);
            c.fill_rect(tx + 1, ty + 13, tw - 2, 1, CARD_BORDER);
            c.fill_rect(tx + 1, ty + 18, tw - 2, 1, CARD_BORDER);
            // Center vertical divider
            c.fill_rect(tx + 22, ty + 1, 1, th - 2, STATUS_BORDER);
            // Right-aligned crisp value bars in X and Y columns
            for (ry, xlen, ylen, ycol) in [
                (ty + 10, 7, 11, CASIO_BLUE_DARK),
                (ty + 15, 9, 13, CASIO_RED),
                (ty + 20, 8, 12, CASIO_BLUE_DARK),
            ] {
                c.fill_rect(tx + 19 - xlen, ry, xlen, 2, BLACK);
                c.fill_rect(tx + 41 - ylen, ry, ylen, 2, ycol);
            }
            c.stroke_rect(tx, ty, tw, th, CASIO_BLUE_DARK);
        }

        AppId::Recursion => {
            // Crisp 'an' sequence badge + discrete stepped/dot exponential sequence plot
            c.fill_vgradient(ix + 1, iy + 1, 48, 27, [252, 248, 255, 255], [238, 232, 248, 255]);
            // Subtle axes
            c.fill_rect(ix + 5, iy + 24, 41, 1, AXIS_GRAY);
            c.fill_rect(ix + 5, iy + 3, 1, 22, AXIS_GRAY);
            // Crisp pixel-art 'a' + subscript 'n' in Casio Magenta
            draw_mini_5x5(c, ix + 8, iy + 4, [b".###.", b"....#", b".####", b"#...#", b".####"], CASIO_MAGENTA, clip);
            draw_mini_5x5(c, ix + 14, iy + 7, [b".....", b"####.", b"#...#", b"#...#", b"#...#"], CASIO_BLUE_DARK, clip);
            // Rising discrete sequence stems + colorful nodes + connecting growth steps
            let pts: [(i32, i32, Rgba); 5] = [
                (ix + 11, iy + 22, CASIO_CYAN),
                (ix + 19, iy + 20, CASIO_BLUE),
                (ix + 27, iy + 16, CASIO_GREEN),
                (ix + 35, iy + 11, CASIO_ORANGE),
                (ix + 43, iy + 5, CASIO_RED),
            ];
            for w in pts.windows(2) {
                // Step horizontal then vertical like Casio cobweb/staircase
                c.draw_line_clipped(w[0].0, w[0].1, w[1].0, w[0].1, [168, 176, 200, 255], clip);
                c.draw_line_clipped(w[1].0, w[0].1, w[1].0, w[1].1, [168, 176, 200, 255], clip);
                c.draw_line_clipped(w[0].0, w[0].1, w[1].0, w[1].1, CASIO_BLUE, clip);
            }
            for &(px, py, col) in &pts {
                c.fill_rect(px, py, 1, iy + 24 - py, [196, 204, 224, 255]);
                c.fill_rect(px - 1, py - 1, 3, 3, col);
                put_clipped(c, px, py, WHITE, clip);
            }
        }

        AppId::ConicGraphs => {
            // Iconic Casio 3D shaded blue cone sliced by glowing orange conic ellipse + focus dot
            c.fill_vgradient(ix + 1, iy + 1, 48, 27, [248, 251, 255, 255], [232, 240, 252, 255]);
            // Subtle coordinate cross behind cone
            c.fill_rect(ix + 4, iy + 23, 42, 1, GRID_LIGHT);
            c.fill_rect(ix + 22, iy + 3, 1, 22, GRID_LIGHT);

            // 3D shaded cyan-blue cone centered at x = ix + 24, apex at iy + 3, solid curved base at iy + 23..26
            let cx = ix + 24;
            for row in 0..21 {
                let half_w = ((row as f64) * 0.72) as i32;
                let py = iy + 3 + row;
                for dx in -half_w..=half_w {
                    let norm = if half_w > 0 { (dx as f64) / (half_w as f64) } else { 0.0 };
                    let shade = (1.0 - ((norm + 0.35).abs() * 0.85)).clamp(0.15, 1.0);
                    let col = [
                        (26.0 + shade * 140.0) as u8,
                        (88.0 + shade * 135.0) as u8,
                        (182.0 + shade * 70.0) as u8,
                        255,
                    ];
                    put_clipped(c, cx + dx, py, col, clip);
                }
                put_clipped(c, cx - half_w, py, CASIO_BLUE_DARK, clip);
                put_clipped(c, cx + half_w, py, CASIO_BLUE_DARK, clip);
            }
            // Solid shaded curved base cap of the 3D cone (zero white gap)
            for dx in -14..=14 {
                let u = (dx as f64) / 14.5;
                let max_dy = ((1.0 - u * u).max(0.0).sqrt() * 2.6).round() as i32;
                let shade = (1.0 - ((u + 0.35).abs() * 0.85)).clamp(0.12, 0.9);
                let fill_col = [
                    (22.0 + shade * 124.0) as u8,
                    (78.0 + shade * 120.0) as u8,
                    (166.0 + shade * 68.0) as u8,
                    255,
                ];
                for dy in 0..=max_dy {
                    let col = if dy == max_dy { CASIO_BLUE_DARK } else { fill_col };
                    put_clipped(c, cx + dx, iy + 23 + dy, col, clip);
                }
            }
            // Glowing angled orange conic section slice across the cone
            for deg in 0..360 {
                let a = (deg as f64).to_radians();
                let ex = a.cos() * 11.5;
                let ey = a.sin() * 3.6 - ex * 0.28;
                let px = cx + ex.round() as i32;
                let py = iy + 15 + ey.round() as i32;
                let col = if a.sin() >= 0.0 { CASIO_ORANGE } else { [255, 198, 92, 255] };
                put_clipped(c, px, py, col, clip);
                if a.sin() >= 0.0 {
                    put_clipped(c, px, py + 1, CASIO_RED, clip);
                }
            }
            // Bright focus marker inside conic slice
            c.fill_rect(cx - 1, iy + 14, 3, 3, SHIFT_YELLOW);
            c.set_pixel(cx, iy + 15, CASIO_RED);
        }

        AppId::Equation => {
            // Crisp two-line quadratic equation plaque: aX²+bX / +c=0
            c.fill_vgradient(ix + 1, iy + 1, 48, 27, WHITE, [240, 245, 254, 255]);
            // Left royal-blue accent strip
            c.fill_vgradient(ix + 2, iy + 3, 2, 23, CASIO_BLUE_SHEEN, CASIO_BLUE_DARK);
            // Subtle divider line
            c.fill_rect(ix + 6, iy + 14, 41, 1, GRID_LIGHT);
            // Top line: "aX²+bX" (6 chars = 41px -> ix+6..ix+47)
            c.draw_text(ix + 6, iy + 4, "aX²+bX", CASIO_BLUE_DARK, 1);
            // Bottom line: "+c=0" right-aligned with red '=0' & answer underline
            c.draw_text(ix + 17, iy + 17, "+c", CASIO_BLUE, 1);
            c.draw_text(ix + 31, iy + 17, "=0", CASIO_RED, 1);
            c.fill_rect(ix + 31, iy + 25, 14, 1, CASIO_RED);
        }

        AppId::Program => {
            // Glossy mini Casio-BASIC dark code terminal window with syntax-colored lines
            c.fill_rect(ix + 1, iy + 1, 48, 27, [214, 224, 240, 255]);
            let (wx, wy, ww, wh) = (ix + 3, iy + 3, 44, 23);
            // Window title bar
            c.fill_vgradient(wx + 1, wy + 1, ww - 2, 5, CASIO_BLUE_SHEEN, CASIO_BLUE_DARK);
            c.fill_rect(wx + 3, wy + 2, 2, 2, [255, 112, 112, 255]);
            c.fill_rect(wx + 7, wy + 2, 2, 2, SHIFT_YELLOW);
            c.fill_rect(wx + 11, wy + 2, 2, 2, [92, 224, 120, 255]);
            // Dark navy console body
            c.fill_vgradient(wx + 1, wy + 6, ww - 2, wh - 7, [22, 32, 50, 255], [12, 18, 30, 255]);
            // Crisp glowing '>_' prompt & colored Casio-BASIC syntax lines
            c.draw_text(wx + 4, wy + 8, ">", SHIFT_YELLOW, 1);
            c.fill_rect(wx + 12, wy + 9, 10, 2, [82, 218, 244, 255]);
            c.fill_rect(wx + 24, wy + 9, 13, 2, [104, 232, 136, 255]);
            c.fill_rect(wx + 8, wy + 14, 15, 2, [255, 186, 86, 255]);
            c.fill_rect(wx + 25, wy + 14, 9, 2, WHITE);
            c.fill_rect(wx + 8, wy + 19, 11, 2, [104, 232, 136, 255]);
            c.fill_rect(wx + 21, wy + 18, 4, 3, SHIFT_YELLOW); // block cursor
            c.stroke_rect(wx, wy, ww, wh, SOFTKEY_DARK);
        }

        AppId::System => {
            // Interlocking 3D metallic steel-blue main gear + golden-orange secondary gear
            c.fill_vgradient(ix + 1, iy + 1, 48, 27, [240, 245, 253, 255], [216, 227, 244, 255]);
            // Main 8-tooth metallic steel-blue gear
            draw_gear(
                c, ix + 19, iy + 14, 10.6, 8.0, 3.6, 8, 0.2,
                [214, 228, 248, 255], [92, 114, 148, 255], SOFTKEY_DARK, clip,
            );
            // Bright metallic inner hub ring
            c.fill_circle(ix + 19, iy + 14, 2, WHITE);
            // Meshing 6-tooth golden-orange secondary gear
            draw_gear(
                c, ix + 36, iy + 19, 7.2, 5.2, 2.2, 6, 0.55,
                [255, 218, 92, 255], CASIO_ORANGE, [142, 68, 10, 255], clip,
            );
            c.fill_circle(ix + 36, iy + 19, 1, WHITE);
            // Tiny crisp status LED accent in top-right
            c.fill_rect(ix + 41, iy + 4, 4, 4, CASIO_GREEN);
            c.set_pixel(ix + 42, iy + 5, [152, 244, 168, 255]);
            c.stroke_rect(ix + 40, iy + 3, 6, 6, [18, 92, 38, 255]);
        }
    }
}
