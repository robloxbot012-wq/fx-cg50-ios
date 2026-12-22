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
            os.menu_sel = idx; os.mode = ScreenMode::App(AppId::from_u8(idx as u8));
        },
    }
}

pub fn render_menu(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    for (i, app) in AppId::ALL.iter().enumerate() {
        draw_app_icon(c, *app, 10 + ((i % 4) as i32) * 93, BODY_Y + 7 + ((i / 4) as i32) * 53, i == os.menu_sel);
    }
    let sel = AppId::from_u8(os.menu_sel as u8);
    c.fill_vgradient(0, SOFTKEY_Y, 384, 24, STATUS_TOP, STATUS_BOT);
    c.fill_rect(0, SOFTKEY_Y, 384, 1, STATUS_BORDER);
    c.draw_text_centered(192, SOFTKEY_Y + 7, &format!("[{}] {}", sel.shortcut(), sel.title()), CASIO_BLUE_DARK, 1);
}

pub fn handle_setup_key(os: &mut Cg50Os, key: KeyId) {
    match key {
        KeyId::Up => os.setup_row = (os.setup_row + 7) % 8,
        KeyId::Down => os.setup_row = (os.setup_row + 1) % 8,
        KeyId::Exit => os.mode = os.prev_mode,
        KeyId::F1 | KeyId::F2 | KeyId::F3 | KeyId::F4 => {
            let f = match key { KeyId::F1 => 0, KeyId::F2 => 1, KeyId::F3 => 2, _ => 3 };
            match os.setup_row {
                0 => os.setup.math_io = f == 0, 1 => os.setup.mixed_frac = f == 0,
                2 => os.setup.angle = match f { 0 => AngleUnit::Deg, 1 => AngleUnit::Rad, _ => AngleUnit::Gra },
                3 => os.setup.display_fmt = match f { 0 => DisplayFormat::Fix(2), 1 => DisplayFormat::Sci(3), 2 => DisplayFormat::Norm1, _ => DisplayFormat::Norm2 },
                4 => os.setup.complex = f == 1, 5 => os.setup.grid = f == 0, 6 => os.setup.axes = f == 0, _ => os.setup.coord = f == 0,
            }
            os.sync_ctx_from_setup();
        }
        _ => {}
    }
}

pub fn render_setup(os: &Cg50Os, c: &mut Canvas) {
    c.fill_rect(0, BODY_Y, 384, BODY_H, WHITE);
    let rows = [
        ("Input/Output", if os.setup.math_io { "Math" } else { "Line" }.into()),
        ("Frac Result", if os.setup.mixed_frac { "a b/c" } else { "d/c" }.into()),
        ("Angle", os.setup.angle.label().into()), ("Display", os.setup.display_fmt.label()),
        ("Complex Mode", if os.setup.complex { "a+bi" } else { "Real" }.into()),
        ("Grid", if os.setup.grid { "On" } else { "Off" }.into()),
        ("Axes", if os.setup.axes { "On" } else { "Off" }.into()), ("Coord", if os.setup.coord { "On" } else { "Off" }.into()),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let (y, sel) = (BODY_Y + 4 + (i as i32) * 20, i == os.setup_row);
        c.fill_rect(6, y, 372, 19, if sel { CASIO_BLUE_DARK } else if i % 2 == 1 { ROW_ALT } else { WHITE });
        c.fill_rect(6, y + 19, 372, 1, GRID_LIGHT);
        c.draw_text(14, y + 5, k, if sel { WHITE } else { BLACK }, 1);
        c.draw_text(184, y + 5, &format!(":{}", v), if sel { SHIFT_YELLOW } else { CASIO_BLUE_DARK }, 1);
    }
    let sk = match os.setup_row {
        0 => [SoftKey::action("Math"), SoftKey::action("Line"), None, None, None, None],
        1 => [SoftKey::action("ab/c"), SoftKey::action("d/c"), None, None, None, None],
        2 => [SoftKey::action("Deg"), SoftKey::action("Rad"), SoftKey::action("Gra"), None, None, None],
        3 => [SoftKey::action("Fix2"), SoftKey::action("Sci3"), SoftKey::action("Norm1"), SoftKey::action("Norm2"), None, None],
        4 => [SoftKey::action("Real"), SoftKey::action("a+bi"), None, None, None, None],
        _ => [SoftKey::action("On"), SoftKey::action("Off"), None, None, None, None],
    };
    draw_softkey_bar(c, &sk);
}
