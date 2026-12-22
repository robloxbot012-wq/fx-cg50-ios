use crate::display::{AngleUnit, AppId};
use crate::math::{DisplayFormat, Value};
use super::edit::TextEdit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenMode { MainMenu, Setup, App(AppId), PowerOff }

#[derive(Debug, Clone)]
pub struct SetupConfig {
    pub math_io: bool,
    pub mixed_frac: bool,
    pub angle: AngleUnit,
    pub display_fmt: DisplayFormat,
    pub complex: bool,
    pub grid: bool,
    pub axes: bool,
    pub labels: bool,
    pub coord: bool,
}

impl Default for SetupConfig {
    fn default() -> Self {
        Self {
            math_io: true, mixed_frac: false, angle: AngleUnit::Deg,
            display_fmt: DisplayFormat::Norm1, complex: false,
            grid: true, axes: true, labels: true, coord: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VWindow {
    pub xmin: f64, pub xmax: f64, pub xscale: f64,
    pub ymin: f64, pub ymax: f64, pub yscale: f64,
}

impl VWindow {
    pub fn init() -> Self { Self { xmin: -6.3, xmax: 6.3, xscale: 1.0, ymin: -3.1, ymax: 3.1, yscale: 1.0 } }
    pub fn std_win() -> Self { Self { xmin: -10.0, xmax: 10.0, xscale: 1.0, ymin: -10.0, ymax: 10.0, yscale: 1.0 } }
    pub fn trig(angle: AngleUnit) -> Self {
        match angle {
            AngleUnit::Deg => Self { xmin: -360.0, xmax: 360.0, xscale: 90.0, ymin: -1.6, ymax: 1.6, yscale: 0.5 },
            AngleUnit::Rad => Self { xmin: -6.2831853, xmax: 6.2831853, xscale: 1.5707963, ymin: -1.6, ymax: 1.6, yscale: 0.5 },
            AngleUnit::Gra => Self { xmin: -400.0, xmax: 400.0, xscale: 100.0, ymin: -1.6, ymax: 1.6, yscale: 0.5 },
        }
    }
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub expr: String,
    pub result: Result<Value, String>,
    pub force_decimal: bool,
    pub mixed_override: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunBank { Home, Del, Math, Optn1, Optn2, Vars, MatSelect, MatEdit }

#[derive(Debug, Clone)]
pub struct RunMatrixState {
    pub history: Vec<HistoryEntry>,
    pub input: TextEdit,
    pub bank: RunBank,
    pub hist_cursor: Option<usize>,
    pub mat_idx: usize,
    pub mat_r: usize,
    pub mat_c: usize,
    pub mat_edit: TextEdit,
    pub mat_editing: bool,
}

impl Default for RunMatrixState {
    fn default() -> Self {
        Self {
            history: Vec::new(), input: TextEdit::default(), bank: RunBank::Home,
            hist_cursor: None, mat_idx: 0, mat_r: 0, mat_c: 0, mat_edit: TextEdit::default(), mat_editing: false,
        }
    }
}
