use sh7305_core::peripherals::lcd_r61524::{LCD_HEIGHT, LCD_WIDTH, RGBA_FB_LEN};

use super::font_ascii::{glyph_bits, ADVANCE_X, GLYPH_H, GLYPH_W};
use super::palette::Rgba;

#[derive(Debug, Clone, Copy)]
pub struct ClipRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl ClipRect {
    pub const FULL: Self = Self { x0: 0, y0: 0, x1: LCD_WIDTH as i32, y1: LCD_HEIGHT as i32 };
}

pub struct Canvas {
    pub pixels: Box<[u8; RGBA_FB_LEN]>,
}

impl Canvas {
    pub fn new() -> Self {
        Self { pixels: Box::new([255u8; RGBA_FB_LEN]) }
    }

    pub fn clear(&mut self, color: Rgba) {
        for px in self.pixels.chunks_exact_mut(4) {
            px.copy_from_slice(&color);
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, c: Rgba) {
        if x >= 0 && y >= 0 && x < LCD_WIDTH as i32 && y < LCD_HEIGHT as i32 {
            let off = ((y as usize) * LCD_WIDTH + (x as usize)) * 4;
            self.pixels[off..off + 4].copy_from_slice(&c);
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        if w <= 0 || h <= 0 { return; }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(LCD_WIDTH as i32);
        let y1 = (y + h).min(LCD_HEIGHT as i32);
        for py in y0..y1 {
            let row = (py as usize) * LCD_WIDTH;
            for px in x0..x1 {
                let off = (row + px as usize) * 4;
                self.pixels[off..off + 4].copy_from_slice(&c);
            }
        }
    }

    pub fn fill_vgradient(&mut self, x: i32, y: i32, w: i32, h: i32, top: Rgba, bot: Rgba) {
        if w <= 0 || h <= 0 { return; }
        let den = (h - 1).max(1);
        for row in 0..h {
            let lerp = |a: u8, b: u8| -> u8 {
                let v = (a as i32) * (den - row) + (b as i32) * row;
                (v / den).clamp(0, 255) as u8
            };
            let c = [lerp(top[0], bot[0]), lerp(top[1], bot[1]), lerp(top[2], bot[2]), 255];
            self.fill_rect(x, y + row, w, 1, c);
        }
    }

    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        if w <= 0 || h <= 0 { return; }
        self.fill_rect(x, y, w, 1, c);
        self.fill_rect(x, y + h - 1, w, 1, c);
        self.fill_rect(x, y, 1, h, c);
        self.fill_rect(x + w - 1, y, 1, h, c);
    }

    pub fn draw_line_clipped(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: Rgba, clip: ClipRect) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            if x0 >= clip.x0 && x0 < clip.x1 && y0 >= clip.y0 && y0 < clip.y1 {
                self.set_pixel(x0, y0, c);
            }
            if x0 == x1 && y0 == y1 { break; }
            let e2 = err * 2;
            if e2 >= dy { err += dy; x0 += sx; }
            if e2 <= dx { err += dx; y0 += sy; }
        }
    }

    pub fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, c: Rgba) {
        let rr = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= rr { self.set_pixel(cx + dx, cy + dy, c); }
            }
        }
    }

    pub fn measure_text(text: &str, scale: i32) -> i32 {
        (text.chars().count() as i32) * ADVANCE_X * scale
    }

    pub fn draw_text(&mut self, mut x: i32, y: i32, text: &str, c: Rgba, scale: i32) {
        for ch in text.chars() {
            let bits = glyph_bits(ch);
            for gy in 0..GLYPH_H {
                for gx in 0..GLYPH_W {
                    if ((bits >> (gy * GLYPH_W + gx)) & 1) != 0 {
                        self.fill_rect(x + gx * scale, y + gy * scale, scale, scale, c);
                    }
                }
            }
            x += ADVANCE_X * scale;
        }
    }

    pub fn draw_text_right(&mut self, right_x: i32, y: i32, text: &str, c: Rgba, scale: i32) {
        let w = Self::measure_text(text, scale);
        self.draw_text(right_x - w, y, text, c, scale);
    }

    pub fn draw_text_centered(&mut self, cx: i32, y: i32, text: &str, c: Rgba, scale: i32) {
        let w = Self::measure_text(text, scale);
        self.draw_text(cx - w / 2, y, text, c, scale);
    }
}
