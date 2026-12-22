use sh7305_core::KeyId;

use crate::display::*;
use crate::os::Cg50Os;

/// Bit-packed System Manager state stored cleanly inside `os.extras.sys_tab`:
/// - bits 0..3:  active screen (`0`=Main, `1`=Display, `2`=Power, `3`=Language, `4`=Version, `5`=Reset)
/// - bits 4..7:  highlighted Main Menu row (`0..4`)
/// - bits 8..11: backlight/contrast level (`0` -> default 3, else `1..=5`)
/// - bit 12:     auto power off (`0` -> 10 Min, `1` -> 60 Min)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SysState {
    tab: usize,
    sel: usize,
    brightness: usize,
    apo_60: bool,
}

impl SysState {
    fn decode(raw: usize) -> Self {
        let tab = (raw & 0xF).min(5);
        let sel = ((raw >> 4) & 0xF).min(4);
        let b_raw = (raw >> 8) & 0xF;
        let brightness = if b_raw == 0 { 3 } else { b_raw.clamp(1, 5) };
        let apo_60 = ((raw >> 12) & 1) != 0;
        Self { tab, sel, brightness, apo_60 }
    }

    fn encode(self) -> usize {
        (self.tab.min(5))
            | (self.sel.min(4) << 4)
            | (self.brightness.clamp(1, 5) << 8)
            | ((self.apo_60 as usize) << 12)
    }
}

pub fn handle_sys_key(os: &mut Cg50Os, key: KeyId) {
    let mut st = SysState::decode(os.extras.sys_tab);

    match st.tab {
        0 => match key {
            KeyId::Up => st.sel = (st.sel + 4) % 5,
            KeyId::Down => st.sel = (st.sel + 1) % 5,
            KeyId::Exe => st.tab = st.sel + 1,
            KeyId::F1 | KeyId::Key1 => { st.sel = 0; st.tab = 1; }
            KeyId::F2 | KeyId::Key2 => { st.sel = 1; st.tab = 2; }
            KeyId::F3 | KeyId::Key3 => { st.sel = 2; st.tab = 3; }
            KeyId::F4 | KeyId::Key4 => { st.sel = 3; st.tab = 4; }
            KeyId::F5 | KeyId::Key5 => { st.sel = 4; st.tab = 5; }
            _ => {}
        },
        1 => match key {
            // Display Settings: Left/Right and F1/F2 adjust contrast/backlight; F3 resets; F4/F5 no-op
            KeyId::Left | KeyId::Sub | KeyId::F1 => st.brightness = st.brightness.saturating_sub(1).max(1),
            KeyId::Right | KeyId::Add | KeyId::F2 => st.brightness = (st.brightness + 1).min(5),
            KeyId::F3 => st.brightness = 3,
            KeyId::F6 | KeyId::Exit => st.tab = 0,
            _ => {}
        },
        2 => match key {
            // Power Properties: F1/Left = 10 Min, F2/Right = 60 Min; F3..F5 no-op
            KeyId::F1 | KeyId::Left => st.apo_60 = false,
            KeyId::F2 | KeyId::Right => st.apo_60 = true,
            KeyId::F6 | KeyId::Exit => st.tab = 0,
            _ => {}
        },
        3 | 4 => match key {
            // Language & Version: only Exit / F6 / Exe return to System Manager menu; F1..F5 no-op
            KeyId::F6 | KeyId::Exit | KeyId::Exe => st.tab = 0,
            _ => {}
        },
        5 => match key {
            // Reset confirmation dialog: F1 confirms reset, F6/Exit cancels; F2..F5 no-op
            KeyId::F1 => {
                os.reset_memory();
                return;
            }
            KeyId::F6 | KeyId::Exit => st.tab = 0,
            _ => {}
        },
        _ => st.tab = 0,
    }

    os.extras.sys_tab = st.encode();
}

pub fn render_sys(os: &Cg50Os, c: &mut Canvas) {
    let st = SysState::decode(os.extras.sys_tab);
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    match st.tab {
        1 => render_display_settings(st, c),
        2 => render_power_properties(st, c),
        3 => render_language(c),
        4 => render_version(c),
        5 => render_reset(c),
        _ => render_main_menu(st, c),
    }
}

fn draw_sys_header(c: &mut Canvas, title: &str, right_hint: &str) {
    c.fill_vgradient(0, BODY_Y, 384, 21, CASIO_BLUE, CASIO_BLUE_DARK);
    c.fill_rect(0, BODY_Y + 21, 384, 1, SOFTKEY_BORDER);
    c.draw_text(10, BODY_Y + 7, title, WHITE, 1);
    if !right_hint.is_empty() {
        c.draw_text_right(374, BODY_Y + 7, right_hint, CASIO_BLUE_LIGHT, 1);
    }
}

/// Draw a bordered progress meter with strictly inset fill and outer border stroked last
/// so the 1px frame is never overwritten on any edge.
fn draw_meter_bar(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, filled: usize, total: usize, fill_col: Rgba) {
    c.fill_rect(x, y, w, h, ROW_ALT);
    let inner_w = (w - 2).max(0);
    let inner_h = (h - 2).max(0);
    let fill_w = if total == 0 { 0 } else { ((inner_w as usize) * filled.min(total) / total) as i32 };
    if fill_w > 0 && inner_h > 0 {
        c.fill_rect(x + 1, y + 1, fill_w, inner_h, fill_col);
    }
    // Crisp segment ticks strictly inside the border
    if total > 1 && total <= 10 {
        for seg in 1..total {
            let sx = x + 1 + ((inner_w as usize) * seg / total) as i32;
            let tick_col = if sx < x + 1 + fill_w { WHITE } else { CARD_BORDER };
            c.fill_rect(sx, y + 1, 1, inner_h, tick_col);
        }
    }
    c.stroke_rect(x, y, w, h, SOFTKEY_BORDER);
}

fn render_main_menu(st: SysState, c: &mut Canvas) {
    draw_sys_header(c, "System Manager", "OS 03.80");

    let items: [(&str, &str, String); 5] = [
        ("F1", "Display Settings", format!("Lv.{}/5", st.brightness)),
        ("F2", "Power Properties", if st.apo_60 { "90%  60m".into() } else { "90%  10m".into() }),
        ("F3", "Language", "English".into()),
        ("F4", "Version", "03.80".into()),
        ("F5", "Reset", "Memory ▸".into()),
    ];

    let (x0, y0, tw, rh) = (8, BODY_Y + 26, 368, 26);
    c.stroke_rect(x0, y0, tw, rh * 5 + 1, SOFTKEY_BORDER);

    for (i, (fk, name, val)) in items.iter().enumerate() {
        let ry = y0 + (i as i32) * rh;
        let active = i == st.sel;
        let bg = if active { CASIO_BLUE_DARK } else if i % 2 == 1 { ROW_ALT } else { WHITE };
        c.fill_rect(x0 + 1, ry + 1, tw - 2, rh - 1, bg);
        if i > 0 {
            c.fill_rect(x0 + 1, ry, tw - 2, 1, CARD_BORDER);
        }

        // Authentic Casio [F1]..[F5] keycap badge
        let (bx, by, bw, bh) = (x0 + 6, ry + 4, 26, 18);
        if active {
            c.fill_rect(bx, by, bw, bh, SHIFT_YELLOW);
            c.stroke_rect(bx, by, bw, bh, WHITE);
            c.draw_text_centered(bx + bw / 2, by + 5, fk, BLACK, 1);
        } else {
            c.fill_rect(bx, by, bw, bh, CASIO_BLUE_DARK);
            c.stroke_rect(bx, by, bw, bh, SOFTKEY_DARK);
            c.draw_text_centered(bx + bw / 2, by + 5, fk, WHITE, 1);
        }

        c.draw_text(x0 + 40, ry + 9, name, if active { WHITE } else { BLACK }, 1);
        c.draw_text_right(x0 + tw - 10, ry + 9, val, if active { SHIFT_YELLOW } else { INK_MUTED }, 1);
    }

    draw_softkey_bar(c, &[
        SoftKey::action("DISP"),
        SoftKey::action("PWR"),
        SoftKey::action("LANG"),
        SoftKey::action("VER"),
        SoftKey::action("RST"),
        None,
    ]);
}

fn render_display_settings(st: SysState, c: &mut Canvas) {
    draw_sys_header(c, "Display Settings", "◀▶:Adjust");

    // Contrast / Backlight card
    let (cx, cy, cw, ch) = (10, BODY_Y + 28, 364, 76);
    c.fill_rect(cx, cy, cw, ch, WHITE);
    c.stroke_rect(cx, cy, cw, ch, SOFTKEY_BORDER);
    c.fill_rect(cx, cy, cw, 2, CASIO_BLUE);

    c.draw_text(cx + 10, cy + 10, "Backlight & Contrast", BLACK, 1);
    let pct = st.brightness * 20;
    c.draw_text_right(cx + cw - 10, cy + 10, &format!("Level {}/5 ({pct}%)", st.brightness), CASIO_BLUE_DARK, 1);

    draw_meter_bar(c, cx + 10, cy + 28, cw - 20, 18, st.brightness, 5, CASIO_BLUE);

    c.draw_text(cx + 10, cy + 53, "◀ Darker", INK_MUTED, 1);
    c.draw_text_centered(192, cy + 53, "Use ◀ / ▶", CASIO_BLUE_DARK, 1);
    c.draw_text_right(cx + cw - 10, cy + 53, "Lighter ▶", INK_MUTED, 1);

    // Display hardware info card
    let (ix, iy, iw, ih) = (10, BODY_Y + 112, 364, 44);
    c.fill_rect(ix, iy, iw, ih, ROW_ALT);
    c.stroke_rect(ix, iy, iw, ih, CARD_BORDER);
    c.draw_text(ix + 10, iy + 8, "Resolution", INK_MUTED, 1);
    c.draw_text_right(ix + iw - 10, iy + 8, "384×216  65,536 Colors", BLACK, 1);
    c.fill_rect(ix + 1, iy + 22, iw - 2, 1, GRID_LIGHT);
    c.draw_text(ix + 10, iy + 27, "LCD Driver", INK_MUTED, 1);
    c.draw_text_right(ix + iw - 10, iy + 27, "16-bit RGB565 PRIZM", BLACK, 1);

    draw_softkey_bar(c, &[
        SoftKey::action("DARK"),
        SoftKey::action("LGHT"),
        SoftKey::action("INIT"),
        None,
        None,
        SoftKey::action("EXIT"),
    ]);
}

fn render_power_properties(st: SysState, c: &mut Canvas) {
    draw_sys_header(c, "Power Properties", "EXIT:Back");

    // Battery status card
    let (cx, cy, cw, ch) = (10, BODY_Y + 28, 364, 68);
    c.fill_rect(cx, cy, cw, ch, WHITE);
    c.stroke_rect(cx, cy, cw, ch, SOFTKEY_BORDER);
    c.fill_rect(cx, cy, cw, 2, CASIO_GREEN);

    c.draw_text(cx + 10, cy + 10, "Main Battery (AAA × 4)", BLACK, 1);
    c.draw_text_right(cx + cw - 10, cy + 10, "90%  Good", CASIO_GREEN, 1);

    draw_meter_bar(c, cx + 10, cy + 28, cw - 20, 18, 9, 10, CASIO_GREEN);

    c.draw_text(cx + 10, cy + 52, "Battery Type: Alkaline / Ni-MH", INK_MUTED, 1);

    // Auto Power Off card
    let (ax, ay, aw, ah) = (10, BODY_Y + 104, 364, 52);
    c.fill_rect(ax, ay, aw, ah, ROW_ALT);
    c.stroke_rect(ax, ay, aw, ah, CARD_BORDER);
    c.draw_text(ax + 10, ay + 10, "Auto Power Off", BLACK, 1);
    c.draw_text_right(ax + aw - 10, ay + 10, if st.apo_60 { "60 Min" } else { "10 Min" }, CASIO_BLUE_DARK, 1);
    c.fill_rect(ax + 1, ay + 26, aw - 2, 1, GRID_LIGHT);
    c.draw_text(ax + 10, ay + 33, "Backlight Auto-Dim", INK_MUTED, 1);
    c.draw_text_right(ax + aw - 10, ay + 33, "30 Sec", BLACK, 1);

    draw_softkey_bar(c, &[
        if !st.apo_60 { SoftKey::selected("10Min") } else { SoftKey::action("10Min") },
        if st.apo_60 { SoftKey::selected("60Min") } else { SoftKey::action("60Min") },
        None,
        None,
        None,
        SoftKey::action("EXIT"),
    ]);
}

fn render_language(c: &mut Canvas) {
    draw_sys_header(c, "Language", "EXIT:Back");

    let (x0, y0, tw, rh) = (10, BODY_Y + 28, 364, 26);
    c.stroke_rect(x0, y0, tw, rh + 1, SOFTKEY_BORDER);
    c.fill_rect(x0 + 1, y0 + 1, tw - 2, rh - 1, CASIO_BLUE_DARK);
    c.draw_text(x0 + 10, y0 + 9, "▸ English", WHITE, 1);
    c.draw_text_right(x0 + tw - 10, y0 + 9, "Selected", SHIFT_YELLOW, 1);

    let (ix, iy, iw, ih) = (10, BODY_Y + 64, 364, 54);
    c.fill_rect(ix, iy, iw, ih, ROW_ALT);
    c.stroke_rect(ix, iy, iw, ih, CARD_BORDER);
    c.draw_text(ix + 10, iy + 10, "System Message Language", BLACK, 1);
    c.draw_text(ix + 10, iy + 26, "Built-in Pack: English (International)", INK_MUTED, 1);
    c.draw_text(ix + 10, iy + 40, "Model Region: fx-CG50 Global", INK_MUTED, 1);

    draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]);
}

fn render_version(c: &mut Canvas) {
    draw_sys_header(c, "Version", "EXIT:Back");

    let specs = [
        ("OS Version", "03.80.2200", true),
        ("Model", "CASIO fx-CG50 PRIZM", false),
        ("Processor", "SH7305 (SH4AL-DSP)", false),
        ("Display", "384×216  65,536 Colors", false),
        ("Memory", "32MB Flash / 2MB RAM", false),
    ];

    let (x0, y0, tw, rh, col_w) = (10, BODY_Y + 28, 364, 25, 114);
    let total_h = rh * (specs.len() as i32) + 1;
    c.stroke_rect(x0, y0, tw, total_h, SOFTKEY_BORDER);
    c.fill_rect(x0 + col_w, y0, 1, total_h, CARD_BORDER);

    for (i, (k, v, highlight)) in specs.iter().enumerate() {
        let ry = y0 + (i as i32) * rh;
        let bg = if *highlight { CASIO_BLUE_LIGHT } else if i % 2 == 1 { WHITE } else { ROW_ALT };
        c.fill_rect(x0 + 1, ry + 1, col_w - 1, rh - 1, bg);
        c.fill_rect(x0 + col_w + 1, ry + 1, tw - col_w - 2, rh - 1, bg);
        if i > 0 {
            c.fill_rect(x0 + 1, ry, tw - 2, 1, CARD_BORDER);
        }
        c.draw_text(x0 + 10, ry + 9, k, if *highlight { CASIO_BLUE_DARK } else { INK_MUTED }, 1);
        c.draw_text_right(x0 + tw - 10, ry + 9, v, if *highlight { CASIO_BLUE_DARK } else { BLACK }, 1);
    }

    draw_softkey_bar(c, &[None, None, None, None, None, SoftKey::action("EXIT")]);
}

fn render_reset(c: &mut Canvas) {
    draw_sys_header(c, "Reset", "Confirm");

    // Authentic Casio centered modal confirmation dialog with drop shadow and [F1]:Yes / [F6]:No hints
    let (dx, dy, dw, dh) = (20, BODY_Y + 30, 344, 124);
    c.fill_rect(dx + 3, dy + 3, dw, dh, [218, 224, 236, 255]);
    c.fill_rect(dx, dy, dw, dh, WHITE);
    c.stroke_rect(dx, dy, dw, dh, CASIO_BLUE_DARK);
    c.stroke_rect(dx + 1, dy + 1, dw - 2, dh - 2, SOFTKEY_BORDER);

    // Warning header band inside modal
    c.fill_rect(dx + 2, dy + 2, dw - 4, 22, [255, 240, 240, 255]);
    c.fill_rect(dx + 2, dy + 24, dw - 4, 1, CARD_BORDER);
    c.fill_rect(dx + 10, dy + 6, 16, 14, CASIO_RED);
    c.draw_text_centered(dx + 18, dy + 9, "!", WHITE, 1);
    c.draw_text(dx + 34, dy + 9, "Initialize All Memory?", CASIO_RED, 1);

    // Body warning text
    c.draw_text_centered(192, dy + 36, "Reset Setup & Main Memory?", BLACK, 1);
    c.draw_text_centered(192, dy + 54, "All variables, graphs, lists, and", INK_MUTED, 1);
    c.draw_text_centered(192, dy + 68, "settings will be initialized.", INK_MUTED, 1);

    // Footer action hint strip: [F1]:Yes  |  [F6]:No
    c.fill_rect(dx + 2, dy + 88, dw - 4, 1, CARD_BORDER);
    c.fill_rect(dx + 2, dy + 89, dw - 4, dh - 91, ROW_ALT);

    // [F1] : Yes
    c.fill_rect(dx + 20, dy + 97, 26, 18, CASIO_RED);
    c.stroke_rect(dx + 20, dy + 97, 26, 18, BLACK);
    c.draw_text_centered(dx + 33, dy + 102, "F1", WHITE, 1);
    c.draw_text(dx + 52, dy + 102, ": Yes (Reset)", CASIO_RED, 1);

    // [F6] : No
    c.fill_rect(dx + 186, dy + 97, 26, 18, CASIO_BLUE_DARK);
    c.stroke_rect(dx + 186, dy + 97, 26, 18, BLACK);
    c.draw_text_centered(dx + 199, dy + 102, "F6", WHITE, 1);
    c.draw_text(dx + 218, dy + 102, ": No (Cancel)", CASIO_BLUE_DARK, 1);

    draw_softkey_bar(c, &[
        SoftKey::action("YES"),
        None,
        None,
        None,
        None,
        SoftKey::action("NO"),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::os::state::ScreenMode;
    use sh7305_core::HostWallClock;

    fn tap(os: &mut Cg50Os, key: KeyId) {
        os.set_key(key, true);
        os.set_key(key, false);
        os.step_frame();
    }

    fn px_at(os: &Cg50Os, x: usize, y: usize) -> [u8; 4] {
        let fb = os.framebuffer_rgba();
        let off = (y * 384 + x) * 4;
        [fb[off], fb[off + 1], fb[off + 2], fb[off + 3]]
    }

    #[test]
    fn system_menu_nav_subscreen_isolation_contrast_and_reset() {
        let mut os = Cg50Os::new(HostWallClock::default());
        tap(&mut os, KeyId::Ln); // App [C] System Manager
        assert_eq!(os.mode, ScreenMode::App(AppId::System));
        assert_eq!(SysState::decode(os.extras.sys_tab).tab, 0);

        // Main menu Up/Down/EXE opens Display Settings (row 0)
        tap(&mut os, KeyId::Down);
        assert_eq!(SysState::decode(os.extras.sys_tab).sel, 1);
        tap(&mut os, KeyId::Up);
        assert_eq!(SysState::decode(os.extras.sys_tab).sel, 0);
        tap(&mut os, KeyId::Exe);
        assert_eq!(SysState::decode(os.extras.sys_tab).tab, 1);

        // Display Settings: Left/Right adjust brightness cleanly & blank F4/F5 do not jump tabs
        assert_eq!(SysState::decode(os.extras.sys_tab).brightness, 3);
        tap(&mut os, KeyId::Right);
        assert_eq!(SysState::decode(os.extras.sys_tab).brightness, 4);
        tap(&mut os, KeyId::Left);
        tap(&mut os, KeyId::Left);
        assert_eq!(SysState::decode(os.extras.sys_tab).brightness, 2);
        tap(&mut os, KeyId::F4);
        tap(&mut os, KeyId::F5);
        assert_eq!(SysState::decode(os.extras.sys_tab).tab, 1);

        // Verify Display progress bar outer 1px border is completely intact on left/top/bottom
        let bar_x = 20usize;
        let bar_y = (BODY_Y + 56) as usize;
        assert_eq!(px_at(&os, bar_x, bar_y), SOFTKEY_BORDER);
        assert_eq!(px_at(&os, bar_x, bar_y + 9), SOFTKEY_BORDER);
        assert_eq!(px_at(&os, bar_x + 10, bar_y), SOFTKEY_BORDER);
        assert_eq!(px_at(&os, bar_x + 10, bar_y + 17), SOFTKEY_BORDER);
        assert_eq!(px_at(&os, bar_x + 5, bar_y + 9), CASIO_BLUE);

        // Return via F6 EXIT -> Power Properties via F2; verify Power bar border intact & F3..F5 no-op
        tap(&mut os, KeyId::F6);
        assert_eq!(SysState::decode(os.extras.sys_tab).tab, 0);
        tap(&mut os, KeyId::F2);
        assert_eq!(SysState::decode(os.extras.sys_tab).tab, 2);
        assert_eq!(px_at(&os, bar_x, bar_y), SOFTKEY_BORDER);
        assert_eq!(px_at(&os, bar_x + 5, bar_y + 9), CASIO_GREEN);
        tap(&mut os, KeyId::F5);
        assert_eq!(SysState::decode(os.extras.sys_tab).tab, 2);

        // Reset dialog: F6 cancels back to System menu; F1 resets memory
        tap(&mut os, KeyId::Exit);
        tap(&mut os, KeyId::F5);
        assert_eq!(SysState::decode(os.extras.sys_tab).tab, 5);
        tap(&mut os, KeyId::F6);
        assert_eq!(SysState::decode(os.extras.sys_tab).tab, 0);
        assert_eq!(os.mode, ScreenMode::App(AppId::System));
        tap(&mut os, KeyId::F5);
        tap(&mut os, KeyId::F1);
        assert_eq!(os.mode, ScreenMode::MainMenu);
    }
}
