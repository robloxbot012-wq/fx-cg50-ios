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
    pub const fn disabled(label: &'static str) -> Option<Self> {
        Some(Self { label, style: SoftKeyStyle::Disabled })
    }
}

fn draw_badge_box(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, top: Rgba, bot: Rgba, border: Rgba) {
    c.fill_vgradient(x + 1, y + 1, w - 2, h - 2, top, bot);
    c.fill_rect(x + 1, y, w - 2, 1, border);
    c.fill_rect(x + 1, y + h - 1, w - 2, 1, border);
    c.fill_rect(x, y + 1, 1, h - 2, border);
    c.fill_rect(x + w - 1, y + 1, 1, h - 2, border);
}

pub fn draw_status_bar(c: &mut Canvas, st: &StatusBarState) {
    // Glossy two-band Casio PRIZM status bar
    c.fill_vgradient(0, 0, 384, 11, STATUS_SHEEN_TOP, STATUS_SHEEN_MID);
    c.fill_vgradient(0, 11, 384, 12, STATUS_SHEEN_LO, STATUS_SHEEN_BOT);
    c.fill_rect(0, STATUS_H - 1, 384, 1, STATUS_BORDER);

    // Authentic Casio 3-cell glossy battery icon at x=5..23, y=7..17
    c.fill_rect(5, 7, 16, 10, WHITE);
    c.stroke_rect(5, 7, 16, 10, SOFTKEY_DARK);
    c.fill_rect(21, 10, 2, 4, SOFTKEY_DARK);
    for cell in 0..3 {
        let cx = 7 + cell * 4;
        c.fill_rect(cx, 9, 3, 2, [74, 212, 98, 255]);
        c.fill_rect(cx, 11, 3, 4, CASIO_GREEN);
    }

    let mut x = 27;
    if st.shift {
        draw_badge_box(c, x, 4, 15, 15, [255, 226, 78, 255], SHIFT_YELLOW, SOFTKEY_DARK);
        c.draw_text(x + 5, 8, "S", BLACK, 1);
        x += 18;
    }
    if st.alpha || st.alpha_lock {
        let w = if st.alpha_lock { 22 } else { 15 };
        draw_badge_box(c, x, 4, w, 15, [240, 74, 74, 255], ALPHA_RED, SOFTKEY_DARK);
        let lbl = if st.alpha_lock { "AL" } else { "A" };
        c.draw_text(x + if st.alpha_lock { 4 } else { 5 }, 8, lbl, WHITE, 1);
        x += w + 3;
    }

    // Crisp Casio Math / Line mode pill
    let io_lbl = if st.math_io { "Math" } else { "Line" };
    let io_w = Canvas::measure_text(io_lbl, 1) + 6;
    if st.math_io {
        draw_badge_box(c, x, 5, io_w, 13, CASIO_BLUE_SHEEN, CASIO_BLUE_DARK, CASIO_BLUE_DEEP);
    } else {
        draw_badge_box(c, x, 5, io_w, 13, [120, 132, 152, 255], [76, 86, 104, 255], SOFTKEY_DARK);
    }
    c.draw_text(x + 3, 8, io_lbl, WHITE, 1);
    x += io_w + 5;

    let tags: [(&str, Rgba); 4] = [
        (st.angle.label(), BLACK),
        (&st.display_label, [58, 68, 88, 255]),
        (if st.mixed_frac { "ab/c" } else { "d/c" }, [58, 68, 88, 255]),
        (
            if st.complex { "a+bi" } else { "Real" },
            if st.complex { CASIO_MAGENTA } else { [58, 68, 88, 255] },
        ),
    ];

    let title_w = if st.title.is_empty() { 0 } else { Canvas::measure_text(&st.title, 1) + 12 };
    let max_tag_x = (378 - title_w).max(200);

    for (idx, (tag, col)) in tags.iter().enumerate() {
        let tw = Canvas::measure_text(tag, 1);
        if x + tw > max_tag_x {
            break;
        }
        c.draw_text(x, 8, tag, *col, 1);
        x += tw + 6;
        if idx < 3 && x + 2 < max_tag_x {
            c.fill_rect(x - 4, 6, 1, 11, STATUS_BORDER);
            c.fill_rect(x - 3, 6, 1, 11, STATUS_SHEEN_TOP);
        }
    }

    if !st.title.is_empty() {
        let tw = Canvas::measure_text(&st.title, 1);
        let tx = 378 - tw;
        if tx > x + 4 {
            c.fill_rect(tx - 5, 6, 2, 11, CASIO_BLUE);
        }
        c.draw_text(tx, 8, &st.title, CASIO_BLUE_DARK, 1);
    }
}

pub fn draw_softkey_bar(c: &mut Canvas, keys: &[Option<SoftKey>; 6]) {
    let bar_top = [242, 246, 252, 255];
    let bar_bot = [226, 234, 246, 255];
    c.fill_vgradient(0, SOFTKEY_Y, 384, SOFTKEY_H, bar_top, bar_bot);
    c.fill_rect(0, SOFTKEY_Y, 384, 1, STATUS_BORDER);

    for (i, slot) in keys.iter().enumerate() {
        let x = (i as i32) * 64 + 1;
        let w = 62;
        let y = SOFTKEY_Y + 2;
        let h = 21;
        let Some(sk) = slot else { continue };

        match sk.style {
            SoftKeyStyle::Action => {
                // Soft 1px drop shadow along bottom edge
                c.fill_rect(x + 1, y + h, w - 2, 1, CARD_SHADOW);
                // Glossy two-band white/silver Casio keycap
                c.fill_vgradient(x + 1, y + 1, w - 2, 9, WHITE, [242, 246, 252, 255]);
                c.fill_vgradient(x + 1, y + 10, w - 2, h - 11, [228, 234, 244, 255], [208, 217, 232, 255]);
                // Crisp outer frame with 1px chamfered top corners
                c.fill_rect(x + 1, y, w - 2, 1, SOFTKEY_DARK);
                c.fill_rect(x, y + h - 1, w, 1, SOFTKEY_DARK);
                c.fill_rect(x, y + 1, 1, h - 2, SOFTKEY_DARK);
                c.fill_rect(x + w - 1, y + 1, 1, h - 2, SOFTKEY_DARK);
                c.set_pixel(x + 1, y + 1, SOFTKEY_DARK);
                c.set_pixel(x + w - 2, y + 1, SOFTKEY_DARK);
                // Inner top highlight & bottom bevel
                c.fill_rect(x + 2, y + 1, w - 4, 1, WHITE);
                c.fill_rect(x + 1, y + h - 2, w - 2, 1, [176, 188, 208, 255]);
                c.draw_text_centered(x + w / 2, y + 7, sk.label, BLACK, 1);
            }
            SoftKeyStyle::Folder => {
                // Iconic Casio fx-CG50 PRIZM folded-corner submenu key
                c.fill_rect(x + 1, y + h, w - 2, 1, CARD_SHADOW);
                c.fill_vgradient(x + 1, y + 1, w - 2, 9, FOLDER_TOP, [226, 238, 254, 255]);
                c.fill_vgradient(x + 1, y + 10, w - 2, h - 11, [208, 225, 248, 255], FOLDER_BOT);
                // Outer frame (notched at top-right)
                c.fill_rect(x + 1, y, w - 8, 1, CASIO_BLUE_DARK);
                c.fill_rect(x, y + h - 1, w, 1, CASIO_BLUE_DARK);
                c.fill_rect(x, y + 1, 1, h - 2, CASIO_BLUE_DARK);
                c.fill_rect(x + w - 1, y + 7, 1, h - 8, CASIO_BLUE_DARK);
                c.set_pixel(x + 1, y + 1, CASIO_BLUE_DARK);
                c.fill_rect(x + 2, y + 1, w - 9, 1, WHITE);
                c.fill_rect(x + 1, y + h - 2, w - 2, 1, STATUS_BORDER);
                // Cut upper-right triangle to bar background and draw solid dark folded corner tab
                for row in 0..7 {
                    for col in (w - 7 + row)..w {
                        c.set_pixel(x + col, y + row, bar_top);
                    }
                    // Inner solid folded triangle
                    for col in (w - 7)..=(w - 7 + row) {
                        c.set_pixel(x + col, y + row, CASIO_BLUE_DARK);
                    }
                    if row > 0 && row < 6 {
                        c.set_pixel(x + w - 6, y + row, CASIO_BLUE_SHEEN);
                    }
                }
                c.draw_text_centered(x + w / 2 - 2, y + 7, sk.label, CASIO_BLUE_DARK, 1);
            }
            SoftKeyStyle::Selected => {
                // Glossy Casio PRIZM cobalt-blue active softkey
                c.fill_rect(x + 1, y + h, w - 2, 1, CARD_SHADOW);
                c.fill_vgradient(x + 1, y + 1, w - 2, 9, CASIO_BLUE_SHEEN, CASIO_BLUE);
                c.fill_vgradient(x + 1, y + 10, w - 2, h - 11, CASIO_BLUE_DARK, CASIO_BLUE_DEEP);
                c.fill_rect(x + 1, y, w - 2, 1, BLACK);
                c.fill_rect(x, y + h - 1, w, 1, BLACK);
                c.fill_rect(x, y + 1, 1, h - 2, BLACK);
                c.fill_rect(x + w - 1, y + 1, 1, h - 2, BLACK);
                c.set_pixel(x + 1, y + 1, BLACK);
                c.set_pixel(x + w - 2, y + 1, BLACK);
                c.fill_rect(x + 2, y + 1, w - 4, 1, CASIO_BLUE_GLOW);
                c.draw_text_centered(x + w / 2, y + 7, sk.label, WHITE, 1);
            }
            SoftKeyStyle::Disabled => {
                c.fill_rect(x + 1, y + 1, w - 2, h - 2, ROW_ALT);
                c.stroke_rect(x, y, w, h, CARD_BORDER);
                c.draw_text_centered(x + w / 2, y + 7, sk.label, INK_MUTED, 1);
            }
        }
    }
}
