use cg50_os::os::state::ScreenMode;
use cg50_os::display::AppId;
use cg50_os::Cg50Os;
use sh7305_core::{HostWallClock, KeyId};

fn tap(os: &mut Cg50Os, key: KeyId) {
    os.set_key(key, true);
    os.set_key(key, false);
    os.step_frame();
}

#[test]
fn casio_menu_run_matrix_setup_graph_gsolve_and_savestate() {
    let mut os = Cg50Os::new(HostWallClock::default());
    assert_eq!(os.mode, ScreenMode::MainMenu);

    // Press '1' from Main Menu -> opens Run-Matrix
    tap(&mut os, KeyId::Key1);
    assert_eq!(os.mode, ScreenMode::App(AppId::RunMatrix));

    // Type 1/3 [Right] + 1/6 EXE -> exact stacked fraction 1/2, toggle S<->D
    for k in [KeyId::Key1, KeyId::Frac, KeyId::Key3, KeyId::Right, KeyId::Add, KeyId::Key1, KeyId::Frac, KeyId::Key6, KeyId::Exe] {
        tap(&mut os, k);
    }
    assert_eq!(os.run.history.len(), 1);
    assert_eq!(os.run.history[0].expr, "⟦1⟨3⟧+⟦1⟨6⟧");
    assert_eq!(os.run.history[0].result, Ok(cg50_os::math::Value::Exact(cg50_os::math::Rational::new(1, 2).unwrap())));
    assert!(!os.run.history[0].force_decimal);
    tap(&mut os, KeyId::Sd);
    assert!(os.run.history[0].force_decimal);

    // SHIFT + MENU -> SET UP, toggle Angle -> Rad (row 2, F2)
    tap(&mut os, KeyId::Shift);
    tap(&mut os, KeyId::Menu);
    assert_eq!(os.mode, ScreenMode::Setup);
    tap(&mut os, KeyId::Down);
    tap(&mut os, KeyId::Down);
    tap(&mut os, KeyId::F2);
    assert_eq!(os.setup.angle, cg50_os::display::AngleUnit::Rad);
    tap(&mut os, KeyId::Exit);
    assert_eq!(os.mode, ScreenMode::App(AppId::RunMatrix));

    // MENU -> '5' -> Graph -> F6 DRAW -> SHIFT+F5 G-SLV -> F1 ROOT
    tap(&mut os, KeyId::Menu);
    tap(&mut os, KeyId::Key5);
    assert_eq!(os.mode, ScreenMode::App(AppId::Graph));
    tap(&mut os, KeyId::F6);
    tap(&mut os, KeyId::Shift);
    tap(&mut os, KeyId::F5);
    tap(&mut os, KeyId::F1);
    assert!(!os.graph.gsolve_pts.is_empty());

    // Save state -> reset -> load state -> verify restored Graph & history & Rad angle
    let snap = os.save_state();
    os.reset();
    assert_eq!(os.mode, ScreenMode::MainMenu);
    os.load_state(&snap).expect("load os state");
    assert_eq!(os.mode, ScreenMode::App(AppId::Graph));
    assert_eq!(os.setup.angle, cg50_os::display::AngleUnit::Rad);
    assert_eq!(os.run.history.len(), 1);
}

#[test]
fn main_menu_touch_opens_app_and_graph_touch_is_ignored() {
    let mut os = Cg50Os::new(HostWallClock::default());
    assert_eq!(os.mode, ScreenMode::MainMenu);
    // Tap Graph icon (row 1, col 0 -> x=10..94, y=84..132)
    assert!(os.touch_screen(40, 100));
    assert_eq!(os.mode, ScreenMode::App(AppId::Graph));
    // Touching screen inside Graph must NOT navigate (D-pad controls Graph!)
    assert!(!os.touch_screen(40, 100));
    assert_eq!(os.mode, ScreenMode::App(AppId::Graph));
}
