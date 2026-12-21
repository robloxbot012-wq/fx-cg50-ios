use super::canvas::{Canvas, ClipRect};
use super::icons::AppId;
use super::palette::*;

pub fn draw_art(c: &mut Canvas, app: AppId, ix: i32, iy: i32, clip: ClipRect) {
    match app {
        AppId::RunMatrix => {
            c.draw_text(ix + 6, iy + 3, "+", CASIO_BLUE, 1);
            c.draw_text(ix + 27, iy + 3, "-", CASIO_RED, 1);
            c.draw_text(ix + 6, iy + 15, "×", CASIO_GREEN, 1);
            c.draw_text(ix + 27, iy + 15, "÷", CASIO_ORANGE, 1);
        }
        AppId::Statistics => {
            c.fill_rect(ix + 5, iy + 15, 7, 9, CASIO_BLUE);
            c.fill_rect(ix + 15, iy + 8, 7, 16, CASIO_RED);
            c.fill_rect(ix + 25, iy + 12, 7, 12, CASIO_GREEN);
            c.fill_rect(ix + 35, iy + 5, 5, 19, CASIO_ORANGE);
        }
        AppId::EActivity => {
            c.fill_rect(ix + 8, iy + 3, 28, 21, [255, 246, 186, 255]);
            c.stroke_rect(ix + 8, iy + 3, 28, 21, CASIO_ORANGE);
            c.fill_rect(ix + 12, iy + 8, 20, 2, BLACK);
            c.fill_rect(ix + 12, iy + 14, 16, 2, CASIO_BLUE);
            c.fill_rect(ix + 12, iy + 19, 18, 2, INK_MUTED);
        }
        AppId::Spreadsheet => {
            c.fill_rect(ix + 4, iy + 4, 36, 5, CASIO_GREEN);
            for r in 0..4 { c.fill_rect(ix + 4, iy + 4 + r * 6, 36, 1, AXIS_GRAY); }
            for col in 0..4 { c.fill_rect(ix + 4 + col * 12, iy + 4, 1, 19, AXIS_GRAY); }
        }
        AppId::Graph => {
            c.fill_rect(ix + 3, iy + 13, 38, 1, AXIS_GRAY);
            c.fill_rect(ix + 22, iy + 3, 1, 21, AXIS_GRAY);
            for dx in 0..36 {
                let py = iy + 13 - (((dx as f64 / 36.0) * std::f64::consts::TAU).sin() * 9.0) as i32;
                c.fill_rect(ix + 4 + dx, py, 1, 2, CASIO_BLUE);
            }
            c.draw_line_clipped(ix + 5, iy + 22, ix + 39, iy + 5, CASIO_RED, clip);
        }
        AppId::DynaGraph => {
            c.fill_rect(ix + 3, iy + 13, 38, 1, AXIS_GRAY);
            for (amp, col) in [(4.0, CASIO_CYAN), (8.0, CASIO_BLUE), (11.0, CASIO_MAGENTA)] {
                for dx in 0..36 {
                    let py = iy + 13 - (((dx as f64 / 36.0) * std::f64::consts::TAU).sin() * amp) as i32;
                    c.set_pixel(ix + 4 + dx, py, col);
                }
            }
        }
        AppId::Table => {
            c.fill_rect(ix + 5, iy + 4, 34, 6, CASIO_BLUE);
            c.draw_text(ix + 8, iy + 12, "X Y", BLACK, 1);
            c.fill_rect(ix + 22, iy + 4, 1, 20, AXIS_GRAY);
        }
        AppId::Recursion => {
            c.draw_text(ix + 4, iy + 4, "an", CASIO_MAGENTA, 1);
            c.draw_line_clipped(ix + 6, iy + 22, ix + 20, iy + 16, CASIO_BLUE, clip);
            c.draw_line_clipped(ix + 20, iy + 16, ix + 38, iy + 5, CASIO_RED, clip);
        }
        AppId::ConicGraphs => {
            for dx in -12..=12 { c.fill_rect(ix + 22 + dx, iy + 22 - (dx * dx) / 8, 1, 2, CASIO_ORANGE); }
            c.fill_circle(ix + 22, iy + 14, 2, CASIO_RED);
        }
        AppId::Equation => {
            c.draw_text(ix + 4, iy + 4, "aX+", CASIO_BLUE, 1);
            c.draw_text(ix + 14, iy + 15, "=0", CASIO_RED, 1);
        }
        AppId::Program => {
            c.fill_rect(ix + 3, iy + 3, 38, 21, SOFTKEY_DARK);
            c.draw_text(ix + 7, iy + 9, ">_", SHIFT_YELLOW, 1);
        }
        AppId::System => {
            c.fill_circle(ix + 22, iy + 13, 8, AXIS_GRAY);
            c.fill_rect(ix + 20, iy + 3, 4, 21, AXIS_GRAY);
            c.fill_rect(ix + 12, iy + 11, 20, 4, AXIS_GRAY);
            c.fill_circle(ix + 22, iy + 13, 4, WHITE);
        }
    }
}
