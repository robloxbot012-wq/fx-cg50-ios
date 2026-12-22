pub mod app_states;
pub mod edit;
pub mod extra_states;
pub mod frac_edit;
pub mod key_input;
pub mod savestate;
pub mod state;

use sha2::{Digest, Sha256};
use sh7305_core::{peripherals::lcd_r61524::RGBA_FB_LEN, HostWallClock, KeyId};

use crate::apps;
use crate::display::*;
use crate::math::EvalContext;
use app_states::{EquationState, GraphState, TableState};
use extra_states::{ConicState, ExtrasState, StatsState};
use state::{RunMatrixState, ScreenMode, SetupConfig};

pub struct Cg50Os {
    pub mode: ScreenMode,
    pub prev_mode: ScreenMode,
    pub menu_sel: usize,
    pub setup_row: usize,
    pub shift: bool,
    pub alpha: bool,
    pub alpha_lock: bool,
    pub setup: SetupConfig,
    pub ctx: EvalContext,
    pub run: RunMatrixState,
    pub graph: GraphState,
    pub table: TableState,
    pub eq: EquationState,
    pub stats: StatsState,
    pub conic: ConicState,
    pub extras: ExtrasState,
    pub clock: HostWallClock,
    pub frame_counter: u64,
    pub dirty: bool,
    pub canvas: Canvas,
}

impl Cg50Os {
    pub fn new(clock: HostWallClock) -> Self {
        let mut os = Self {
            mode: ScreenMode::MainMenu, prev_mode: ScreenMode::MainMenu, menu_sel: 0, setup_row: 0,
            shift: false, alpha: false, alpha_lock: false,
            setup: SetupConfig::default(), ctx: EvalContext::default(),
            run: RunMatrixState::default(), graph: GraphState::default(), table: TableState::default(),
            eq: EquationState::default(), stats: StatsState::default(), conic: ConicState::default(),
            extras: ExtrasState::default(), clock, frame_counter: 0, dirty: true, canvas: Canvas::new(),
        };
        os.render();
        os
    }

    pub fn rom_sha256(&self) -> [u8; 32] {
        Sha256::digest(b"OPEN-FX-CG50-OS-V1").into()
    }

    pub fn sync_rtc(&mut self, clock: HostWallClock) { self.clock = clock; self.dirty = true; }
    pub fn sync_ctx_from_setup(&mut self) { self.ctx.angle = self.setup.angle; self.ctx.complex_mode = self.setup.complex; }
    pub fn reset(&mut self) { let clk = self.clock; *self = Self::new(clk); }
    pub fn reset_memory(&mut self) { self.reset(); }
    pub fn framebuffer_rgba(&self) -> &[u8; RGBA_FB_LEN] { &self.canvas.pixels }
    pub fn save_state(&self) -> Vec<u8> { savestate::save_os(self) }
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), &'static str> { let r = savestate::load_os(self, data); if r.is_ok() { self.render(); } r }
}

impl Cg50Os {
    pub fn set_key(&mut self, key: KeyId, pressed: bool) {
        if !pressed { return; }
        self.dirty = true;
        if self.mode == ScreenMode::PowerOff {
            if key == KeyId::AcOn { self.mode = self.prev_mode; }
            return;
        }
        if key == KeyId::Shift { self.shift = !self.shift; if self.shift { self.alpha = false; } return; }
        if key == KeyId::Alpha {
            if self.shift { self.alpha_lock = !self.alpha_lock; self.alpha = self.alpha_lock; self.shift = false; }
            else if self.alpha_lock { self.alpha_lock = false; self.alpha = false; }
            else { self.alpha = !self.alpha; }
            return;
        }
        let (shift, alpha) = (self.shift, self.alpha || self.alpha_lock);
        self.shift = false;
        if !self.alpha_lock { self.alpha = false; }

        if shift && key == KeyId::Menu {
            if self.mode != ScreenMode::Setup { self.prev_mode = self.mode; self.mode = ScreenMode::Setup; }
            return;
        }
        if shift && key == KeyId::AcOn { self.prev_mode = self.mode; self.mode = ScreenMode::PowerOff; return; }
        if key == KeyId::Menu { self.mode = ScreenMode::MainMenu; return; }

        match self.mode {
            ScreenMode::MainMenu => apps::menu_setup::handle_menu_key(self, key),
            ScreenMode::Setup => apps::menu_setup::handle_setup_key(self, key),
            ScreenMode::PowerOff => {}
            ScreenMode::App(app) => match app {
                AppId::RunMatrix => apps::run_matrix::handle_run_key(self, key, shift, alpha),
                AppId::Statistics => apps::statistics::handle_stats_key(self, key, shift, alpha),
                AppId::EActivity => apps::eactivity::handle_eact_key(self, key, shift, alpha),
                AppId::Spreadsheet => apps::extras_a::handle_sheet_key(self, key, shift, alpha),
                AppId::Graph => apps::graph::handle_graph_key(self, key, shift, alpha),
                AppId::DynaGraph => apps::dyna_graph::handle_dyna_key(self, key, shift, alpha),
                AppId::Table => apps::table::handle_table_key(self, key, shift, alpha),
                AppId::Recursion => apps::recursion::handle_rec_key(self, key, shift, alpha),
                AppId::ConicGraphs => apps::conic::handle_conic_key(self, key, shift, alpha),
                AppId::Equation => apps::equation::handle_eq_key(self, key, shift, alpha),
                AppId::Program => apps::program::handle_prog_key(self, key, shift, alpha),
                AppId::System => apps::system::handle_sys_key(self, key),
            },
        }
    }

    pub fn step_frame(&mut self) -> bool {
        self.frame_counter = self.frame_counter.wrapping_add(1);
        if self.frame_counter % 24 == 0 && matches!(self.mode, ScreenMode::App(AppId::RunMatrix)) { self.dirty = true; }
        if self.mode == ScreenMode::App(AppId::DynaGraph) && self.extras.dyna_playing && self.frame_counter % 3 == 0 {
            self.extras.dyna_a = ((self.frame_counter as f64) * 0.04).sin() * 2.5;
            self.dirty = true;
        }
        if self.dirty { self.render(); self.dirty = false; true } else { false }
    }

    pub fn touch_screen(&mut self, lcd_x: u16, lcd_y: u16) -> bool {
        if self.mode != ScreenMode::MainMenu {
            return false;
        }
        let (x, y) = (lcd_x as i32, lcd_y as i32);
        for (i, app) in AppId::ALL.iter().enumerate() {
            let ix = 10 + ((i % 4) as i32) * 93;
            let iy = BODY_Y + 7 + ((i / 4) as i32) * 53;
            if x >= ix && x < ix + 84 && y >= iy && y < iy + 48 {
                self.menu_sel = i;
                self.mode = ScreenMode::App(*app);
                self.shift = false;
                self.alpha = false;
                self.dirty = true;
                self.render();
                return true;
            }
        }
        false
    }

    pub fn render(&mut self) {
        let mut c = Canvas::new();
        if self.mode == ScreenMode::PowerOff {
            c.clear([18, 20, 26, 255]);
            c.draw_text_centered(192, 92, "CASIO fx-CG50", [120, 140, 170, 255], 2);
            c.draw_text_centered(192, 122, "Press AC/ON to Power On", INK_MUTED, 1);
            self.canvas = c;
            return;
        }
        let title = match self.mode {
            ScreenMode::MainMenu => "Main Menu", ScreenMode::Setup => "SET UP",
            ScreenMode::App(a) => a.title(), ScreenMode::PowerOff => "",
        };
        draw_status_bar(&mut c, &StatusBarState {
            shift: self.shift, alpha: self.alpha, alpha_lock: self.alpha_lock,
            math_io: self.setup.math_io, mixed_frac: self.setup.mixed_frac, angle: self.setup.angle,
            display_label: self.setup.display_fmt.label(), complex: self.setup.complex, title: title.into(),
        });
        match self.mode {
            ScreenMode::MainMenu => apps::menu_setup::render_menu(self, &mut c),
            ScreenMode::Setup => apps::menu_setup::render_setup(self, &mut c),
            ScreenMode::PowerOff => {}
            ScreenMode::App(app) => match app {
                AppId::RunMatrix => apps::run_matrix::render_run_matrix(self, &mut c),
                AppId::Statistics => apps::statistics::render_stats(self, &mut c),
                AppId::EActivity => apps::eactivity::render_eact(self, &mut c),
                AppId::Spreadsheet => apps::extras_a::render_sheet(self, &mut c),
                AppId::Graph => apps::graph_plot::render_graph(self, &mut c),
                AppId::DynaGraph => apps::dyna_graph::render_dyna(self, &mut c),
                AppId::Table => apps::table::render_table(self, &mut c),
                AppId::Recursion => apps::recursion::render_rec(self, &mut c),
                AppId::ConicGraphs => apps::conic::render_conic(self, &mut c),
                AppId::Equation => apps::equation::render_equation(self, &mut c),
                AppId::Program => apps::program::render_prog(self, &mut c),
                AppId::System => apps::system::render_sys(self, &mut c),
            },
        }
        self.canvas = c;
    }
}
