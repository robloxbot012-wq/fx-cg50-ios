use super::canvas::Canvas;
use super::palette::*;

pub const STATUS_H: i32 = 24;
pub const SOFTKEY_Y: i32 = 192;
pub const SOFTKEY_H: i32 = 24;
pub const BODY_Y: i32 = STATUS_H;
pub const BODY_H: i32 = SOFTKEY_Y - STATUS_H;

#[derive(Debug, Clone)]
pub struct StatusBarState {
    pub shift: bool,
    pub alpha: bool,
    pub alpha_lock: bool,
    pub math_io: bool,
    pub mixed_frac: bool,
    pub angle: AngleUnit,
    pub display_label: String,
    pub complex: bool,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftKeyStyle {
    Action,
    Folder,
    Selected,
    Disabled,
}

#[derive(Debug, Clone, Copy)]
pub struct SoftKey {
    pub label: &'static str,
    pub style: SoftKeyStyle,
}

impl SoftKey {
    pub const fn action(label: &'static str) -> Option<Self> {
        Some(Self { label, style: SoftKeyStyle::Action })
    }
    pub const fn folder(label: &'static str) -> Option<Self> {
        Some(Self { label, style: SoftKeyStyle::Folder })
    }
    pub const fn selected(label: &'static str) -> Option<Self> {
        Some(Self { label, style: SoftKeyStyle::Selected })
    }
}

pub fn draw_status_bar(c: &mut Canvas, st: &StatusBarState) {
    c.fill_vgradient(0, 0, 384, STATUS_H - 1, STATUS_TOP, STATUS_BOT);
    c.fill_rect(0, STATUS_H - 1, 384, 1, STATUS_BORDER);

    // Authentic Casio 3-cell battery icon at x=6..24, y=7..16
    c.fill_rect(6, 7, 16, 10, WHITE);
    c.stroke_rect(6, 7, 16, 10, BLACK);
    c.fill_rect(22, 10, 2, 4, BLACK);
    for cell in 0..3 { c.fill_rect(8 + cell * 4, 9, 3, 6, CASIO_GREEN); }

    let mut x = 29;
    if st.shift {
        c.fill_rect(x, 4, 15, 15, SHIFT_YELLOW);
        c.stroke_rect(x, 4, 15, 15, BLACK);
        c.draw_text(x + 4, 7, "S", BLACK, 1);
        x += 18;
    }
    if st.alpha || st.alpha_lock {
        let w = if st.alpha_lock { 23 } else { 15 };
        c.fill_rect(x, 4, w, 15, ALPHA_RED);
        c.stroke_rect(x, 4, w, 15, BLACK);
        c.draw_text(x + 4, 7, if st.alpha_lock { "AL" } else { "A" }, WHITE, 1);
        x += w + 3;
    }

    let tags: [&str; 5] = [
        if st.math_io { "Math" } else { "Line" },
        st.angle.label(),
        &st.display_label,
        if st.mixed_frac { "ab/c" } else { "d/c" },
        if st.complex { "a+bi" } else { "Real" },
    ];
    for (idx, tag) in tags.iter().enumerate() {
        let col = if idx == 0 { CASIO_BLUE_DARK } else if idx == 1 { BLACK } else { INK_MUTED };
        c.draw_text(x, 7, tag, col, 1);
        x += Canvas::measure_text(tag, 1) + 5;
        if idx < 4 && x < 290 {
            c.fill_rect(x - 3, 6, 1, 11, STATUS_BORDER);
        }
    }

    if !st.title.is_empty() {
        c.draw_text_right(378, 7, &st.title, CASIO_BLUE_DARK, 1);
    }
}

pub fn draw_softkey_bar(c: &mut Canvas, keys: &[Option<SoftKey>; 6]) {
    c.fill_rect(0, SOFTKEY_Y, 384, SOFTKEY_H, WHITE);
    c.fill_rect(0, SOFTKEY_Y, 384, 1, SOFTKEY_BORDER);
    for (i, slot) in keys.iter().enumerate() {
        let x = (i as i32) * 64 + 2;
        let w = 60;
        let y = SOFTKEY_Y + 3;
        let h = SOFTKEY_H - 4;
        let Some(sk) = slot else { continue };
        match sk.style {
            SoftKeyStyle::Action => {
                c.fill_vgradient(x, y, w, h, WHITE, SOFTKEY_BOT);
                c.stroke_rect(x, y, w, h, SOFTKEY_DARK);
                c.fill_rect(x + 1, y + 1, w - 2, 1, WHITE);
                c.fill_rect(x + 1, y + h - 2, w - 2, 1, CARD_BORDER);
                c.draw_text_centered(x + w / 2, y + 6, sk.label, BLACK, 1);
            }
            SoftKeyStyle::Folder => {
                // Iconic Casio fx-CG50 dark-notched folder tab
                c.fill_vgradient(x, y, w, h, WHITE, SOFTKEY_BOT);
                c.stroke_rect(x, y, w, h, SOFTKEY_DARK);
                c.fill_rect(x + 1, y + 1, w - 2, 1, WHITE);
                for d in 0..7 {
                    c.fill_rect(x + w - 1 - d, y + d, d + 1, 1, WHITE);
                    c.set_pixel(x + w - 1 - d, y + d, SOFTKEY_DARK);
                }
                c.fill_rect(x + w - 7, y + 6, 7, 1, SOFTKEY_DARK);
                c.fill_rect(x + w - 7, y, 1, 6, SOFTKEY_DARK);
                c.draw_text_centered(x + w / 2 - 2, y + 6, sk.label, CASIO_BLUE_DARK, 1);
            }
            SoftKeyStyle::Selected => {
                c.fill_vgradient(x, y, w, h, CASIO_BLUE_DARK, SOFTKEY_DARK);
                c.stroke_rect(x, y, w, h, BLACK);
                c.draw_text_centered(x + w / 2, y + 6, sk.label, WHITE, 1);
            }
            SoftKeyStyle::Disabled => {
                c.fill_rect(x, y, w, h, ROW_ALT);
                c.stroke_rect(x, y, w, h, GRID_LIGHT);
                c.draw_text_centered(x + w / 2, y + 6, sk.label, INK_MUTED, 1);
            }
        }
    }
}
