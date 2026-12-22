use super::edit::TextEdit;
use super::state::VWindow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphView { FuncList, Plot, VWin, Trace, Zoom, Sketch, GSolve, GSolveRes }

#[derive(Debug, Clone)]
pub struct GraphState {
    pub view: GraphView,
    pub selected: usize,
    pub active: [bool; 6],
    pub editing: bool, pub edit: TextEdit,
    pub vwin: VWindow, pub vwin_row: usize, pub vwin_editing: bool, pub vwin_edit: TextEdit,
    pub trace_func: usize, pub trace_x: f64,
    pub gsolve_label: String, pub gsolve_pts: Vec<(f64, f64)>, pub gsolve_idx: usize,
    pub tangent_x: Option<f64>, pub integral_range: Option<(f64, f64, f64)>,
}

impl Default for GraphState {
    fn default() -> Self {
        Self {
            view: GraphView::FuncList, selected: 0, active: [true, true, false, false, false, false],
            editing: false, edit: TextEdit::default(), vwin: VWindow::init(),
            vwin_row: 0, vwin_editing: false, vwin_edit: TextEdit::default(),
            trace_func: 0, trace_x: 0.0, gsolve_label: String::new(), gsolve_pts: Vec::new(),
            gsolve_idx: 0, tangent_x: None, integral_range: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableView { Set, Sheet }

#[derive(Debug, Clone)]
pub struct TableState {
    pub view: TableView, pub start: f64, pub end: f64, pub step: f64,
    pub set_row: usize, pub editing: bool, pub edit: TextEdit, pub scroll: usize,
}

impl Default for TableState {
    fn default() -> Self {
        Self { view: TableView::Sheet, start: -3.0, end: 5.0, step: 1.0, set_row: 0, editing: false, edit: TextEdit::default(), scroll: 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqView { Menu, SimlEdit, SimlSol, PolyEdit, PolySol, Solver }

#[derive(Debug, Clone)]
pub struct EquationState {
    pub view: EqView, pub siml_n: usize,
    pub siml_a: Vec<Vec<f64>>, pub siml_b: Vec<f64>, pub siml_sol: Result<Vec<f64>, String>,
    pub poly_deg: usize, pub poly_c: Vec<f64>, pub poly_sol: Result<Vec<(f64, f64)>, String>,
    pub poly_exact: Result<Vec<crate::math::ExactRoot>, String>,
    pub sol_sel: usize, pub sol_decimal: bool, pub sol_mixed: Option<bool>,
    pub row: usize, pub col: usize, pub editing: bool, pub edit: TextEdit,
    pub solver_expr: TextEdit, pub solver_x: f64, pub solver_msg: String,
}

impl Default for EquationState {
    fn default() -> Self {
        Self {
            view: EqView::Menu, siml_n: 2,
            siml_a: vec![vec![2.0, 1.0], vec![1.0, -1.0]], siml_b: vec![5.0, 1.0],
            siml_sol: Ok(Vec::new()), poly_deg: 2, poly_c: vec![1.0, -3.0, 2.0],
            poly_sol: Ok(Vec::new()), poly_exact: Ok(Vec::new()),
            sol_sel: 0, sol_decimal: false, sol_mixed: None,
            row: 0, col: 0, editing: false, edit: TextEdit::default(),
            solver_expr: TextEdit::from_str("X^2-2=0"), solver_x: 1.0, solver_msg: String::new(),
        }
    }
}
