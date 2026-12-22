use sh7305_core::KeyId;
use crate::display::*;
use crate::math::DisplayFormat;
use crate::os::state::ScreenMode;
use crate::os::Cg50Os;

pub fn handle_menu_key(os: &mut Cg50Os, key: KeyId) {
    match key {
        KeyId::Left => os.menu_sel = if os.menu_sel % 4 == 0 { os.menu_sel + 3 } else { os.menu_sel - 1 },
        KeyId::Right => os.menu_sel = if os.menu_sel % 4 == 3 { os.menu_sel - 3 } else { os.menu_sel + 1 },
        KeyId::Up => os.menu_sel = (os.menu_sel + 8) % 12,
        KeyId::Down => os.menu_sel = (os.menu_sel + 4) % 12,
        KeyId::Exe => os.mode = ScreenMode::App(AppId::from_u8(os.menu_sel as u8)),
        _ => if let Some(idx) = crate::os::key_input::menu_shortcut(key) {
            os.menu_sel = idx;
            os.mode = ScreenMode::App(AppId::from_u8(idx as u8));
        },
    }
}

pub fn render_menu(os: &Cg50Os, c: &mut Canvas) {
    // Cool Casio PRIZM backdrop gradient so 3D tiles pop cleanly
    c.fill_vgradient(0, BODY_Y, 384, BODY_H, MENU_BG_TOP, MENU_BG_BOT);
    for (i, app) in AppId::ALL.iter().enumerate() {
        draw_app_icon(
            c,
            *app,
            10 + ((i % 4) as i32) * 93,
            BODY_Y + 7 + ((i / 4) as i32) * 53,
            i == os.menu_sel,
        );
    }

    // Authentic Casio PRIZM Main Menu footer bar
    let sel = AppId::from_u8(os.menu_sel as u8);
    c.fill_vgradient(0, SOFTKEY_Y, 384, 11, STATUS_SHEEN_TOP, STATUS_SHEEN_MID);
    c.fill_vgradient(0, SOFTKEY_Y + 11, 384, 13, STATUS_SHEEN_LO, STATUS_SHEEN_BOT);
    c.fill_rect(0, SOFTKEY_Y, 384, 1, STATUS_BORDER);

    // Subtle navigation hints on left/right + crisp centered selected app pill
    c.draw_text(8, SOFTKEY_Y + 8, "1-9,A-C", INK_MUTED, 1);
    c.draw_text_right(376, SOFTKEY_Y + 8, "EXE:Open", INK_MUTED, 1);

    let title_str = format!("[{}] {}", sel.shortcut(), sel.title());
    let tw = Canvas::measure_text(&title_str, 1);
    let pw = tw + 16;
    let px = 192 - pw / 2;
    c.fill_vgradient(px + 1, SOFTKEY_Y + 4, pw - 2, 16, WHITE, CASIO_BLUE_LIGHT);
    c.stroke_rect(px, SOFTKEY_Y + 4, pw, 16, STATUS_BORDER);
    c.draw_text_centered(192, SOFTKEY_Y + 8, &title_str, CASIO_BLUE_DARK, 1);
}

fn cycle_setup_row(os: &mut Cg50Os, dir: i32) {
    match os.setup_row {
        0 => os.setup.math_io = !os.setup.math_io,
        1 => os.setup.mixed_frac = !os.setup.mixed_frac,
        2 => {
            let cur = match os.setup.angle { AngleUnit::Deg => 0, AngleUnit::Rad => 1, AngleUnit::Gra => 2 };
            os.setup.angle = match (cur + dir).rem_euclid(3) { 0 => AngleUnit::Deg, 1 => AngleUnit::Rad, _ => AngleUnit::Gra };
        }
        3 => {
            let cur = match os.setup.display_fmt {
                DisplayFormat::Fix(_) => 0,
                DisplayFormat::Sci(_) => 1,
                DisplayFormat::Norm1 => 2,
                DisplayFormat::Norm2 => 3,
            };
            os.setup.display_fmt = match (cur + dir).rem_euclid(4) {
                0 => DisplayFormat::Fix(2),
                1 => DisplayFormat::Sci(3),
                2 => DisplayFormat::Norm1,
                _ => DisplayFormat::Norm2,
            };
        }
        4 => os.setup.complex = !os.setup.complex,
        5 => os.setup.grid = !os.setup.grid,
        6 => os.setup.axes = !os.setup.axes,
        _ => os.setup.coord = !os.setup.coord,
    }
    os.sync_ctx_from_setup();
}

pub fn handle_setup_key(os: &mut Cg50Os, key: KeyId) {
    match key {
        KeyId::Up => os.setup_row = (os.setup_row + 7) % 8,
        KeyId::Down => os.setup_row = (os.setup_row + 1) % 8,
        KeyId::Left => cycle_setup_row(os, -1),
        KeyId::Right | KeyId::Exe => cycle_setup_row(os, 1),
        KeyId::Exit | KeyId::F6 => os.mode = os.prev_mode,
        KeyId::F1 | KeyId::F2 | KeyId::F3 | KeyId::F4 => {
            let f = match key { KeyId::F1 => 0, KeyId::F2 => 1, KeyId::F3 => 2, _ => 3 };
            match os.setup_row {
                0 => if f < 2 { os.setup.math_io = f == 0; },
                1 => if f < 2 { os.setup.mixed_frac = f == 0; },
                2 => if f < 3 { os.setup.angle = match f { 0 => AngleUnit::Deg, 1 => AngleUnit::Rad, _ => AngleUnit::Gra }; },
                3 => os.setup.display_fmt = match f {
                    0 => DisplayFormat::Fix(2),
                    1 => DisplayFormat::Sci(3),
                    2 => DisplayFormat::Norm1,
                    _ => DisplayFormat::Norm2,
                },
                4 => if f < 2 { os.setup.complex = f == 1; },
                5 => if f < 2 { os.setup.grid = f == 0; },
                6 => if f < 2 { os.setup.axes = f == 0; },
                _ => if f < 2 { os.setup.coord = f == 0; },
            }
            os.sync_ctx_from_setup();
        }
        _ => {}
    }
}

pub fn render_setup(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);

    // Authentic Casio fx-CG50 SET UP subheader strip
    c.fill_vgradient(0, BODY_Y, 384, 18, [238, 245, 254, 255], [224, 235, 250, 255]);
    c.fill_rect(0, BODY_Y + 18, 384, 1, STATUS_BORDER);
    c.draw_text(10, BODY_Y + 5, "Set Up", CASIO_BLUE_DARK, 1);
    c.draw_text_right(372, BODY_Y + 5, &format!("Item {}/8", os.setup_row + 1), INK_MUTED, 1);

    let rows: [(&str, String); 8] = [
        ("Input/Output", if os.setup.math_io { "Math" } else { "Line" }.into()),
        ("Frac Result", if os.setup.mixed_frac { "a b/c" } else { "d/c" }.into()),
        ("Angle", os.setup.angle.label().into()),
        ("Display", os.setup.display_fmt.label()),
        ("Complex Mode", if os.setup.complex { "a+bi" } else { "Real" }.into()),
        ("Grid", if os.setup.grid { "On" } else { "Off" }.into()),
        ("Axes", if os.setup.axes { "On" } else { "Off" }.into()),
        ("Coord", if os.setup.coord { "On" } else { "Off" }.into()),
    ];

    let (tx, ty, tw, rh) = (6, BODY_Y + 21, 366, 18);
    let th = rh * 8 + 1;
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = ty + (i as i32) * rh;
        let sel = i == os.setup_row;
        if sel {
            c.fill_vgradient(tx + 1, y + 1, tw - 2, rh - 1, CASIO_BLUE_SHEEN, CASIO_BLUE_DARK);
            c.fill_rect(tx + 1, y + 1, tw - 2, 1, CASIO_BLUE_GLOW);
            c.draw_text(tx + 6, y + 5, "▶", SHIFT_YELLOW, 1);
        } else {
            let bg = if i % 2 == 1 { ROW_ALT } else { WHITE };
            c.fill_rect(tx + 1, y + 1, tw - 2, rh - 1, bg);
            c.fill_rect(tx + 172, y + 1, 1, rh - 1, CARD_BORDER);
        }
        c.fill_rect(tx + 1, y + rh, tw - 2, 1, GRID_LIGHT);
        c.draw_text(tx + 16, y + 5, k, if sel { WHITE } else { BLACK }, 1);
        c.draw_text(tx + 178, y + 5, ":", if sel { CASIO_BLUE_GLOW } else { INK_MUTED }, 1);
        c.draw_text(tx + 188, y + 5, v, if sel { SHIFT_YELLOW } else { CASIO_BLUE_DARK }, 1);
    }
    // Crisp Casio table border
    c.stroke_rect(tx, ty, tw, th, SOFTKEY_BORDER);

    // Subtle right-edge Casio scrollbar thumb
    let sb_x = 375;
    c.fill_rect(sb_x, ty, 5, th, ROW_ALT);
    c.stroke_rect(sb_x, ty, 5, th, CARD_BORDER);
    let thumb_h = (th - 2) / 8;
    let thumb_y = ty + 1 + (os.setup_row as i32) * thumb_h;
    c.fill_rect(sb_x + 1, thumb_y, 3, thumb_h.max(12), CASIO_BLUE);

    let key = |lbl: &'static str, active: bool| -> Option<SoftKey> {
        if active { SoftKey::selected(lbl) } else { SoftKey::action(lbl) }
    };
    let sk = match os.setup_row {
        0 => [key("Math", os.setup.math_io), key("Line", !os.setup.math_io), None, None, None, SoftKey::action("EXIT")],
        1 => [key("ab/c", os.setup.mixed_frac), key("d/c", !os.setup.mixed_frac), None, None, None, SoftKey::action("EXIT")],
        2 => [
            key("Deg", os.setup.angle == AngleUnit::Deg),
            key("Rad", os.setup.angle == AngleUnit::Rad),
            key("Gra", os.setup.angle == AngleUnit::Gra),
            None, None, SoftKey::action("EXIT"),
        ],
        3 => [
            key("Fix2", matches!(os.setup.display_fmt, DisplayFormat::Fix(_))),
            key("Sci3", matches!(os.setup.display_fmt, DisplayFormat::Sci(_))),
            key("Norm1", matches!(os.setup.display_fmt, DisplayFormat::Norm1)),
            key("Norm2", matches!(os.setup.display_fmt, DisplayFormat::Norm2)),
            None, SoftKey::action("EXIT"),
        ],
        4 => [key("Real", !os.setup.complex), key("a+bi", os.setup.complex), None, None, None, SoftKey::action("EXIT")],
        5 => [key("On", os.setup.grid), key("Off", !os.setup.grid), None, None, None, SoftKey::action("EXIT")],
        6 => [key("On", os.setup.axes), key("Off", !os.setup.axes), None, None, None, SoftKey::action("EXIT")],
        _ => [key("On", os.setup.coord), key("Off", !os.setup.coord), None, None, None, SoftKey::action("EXIT")],
    };
    draw_softkey_bar(c, &sk);
}
