use super::edit::TextEdit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsView { Sheet, OneVar, LinReg, QuadReg, Plot }

#[derive(Debug, Clone)]
pub struct StatsState {
    pub view: StatsView,
    pub lists: [Vec<f64>; 4],
    pub row: usize, pub col: usize, pub editing: bool, pub edit: TextEdit,
}

impl Default for StatsState {
    fn default() -> Self {
        Self {
            view: StatsView::Sheet,
            lists: [vec![1.0, 2.0, 3.0, 4.0, 5.0], vec![2.1, 3.9, 6.2, 7.8, 10.1], Vec::new(), Vec::new()],
            row: 0, col: 0, editing: false, edit: TextEdit::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConicView { Select, Edit, Plot }

#[derive(Debug, Clone)]
pub struct ConicState {
    pub view: ConicView, pub kind: usize, // 0=Parabola, 1=Circle, 2=Ellipse, 3=Hyperbola
    pub params: [f64; 4], // [A/R, B, H, K]
    pub row: usize, pub editing: bool, pub edit: TextEdit,
}

impl Default for ConicState {
    fn default() -> Self {
        Self { view: ConicView::Select, kind: 0, params: [0.5, 2.0, 0.0, 0.0], row: 0, editing: false, edit: TextEdit::default() }
    }
}

#[derive(Debug, Clone)]
pub struct ExtrasState {
    pub sheet_cells: [[String; 4]; 8],
    pub sheet_r: usize, pub sheet_c: usize, pub sheet_editing: bool, pub sheet_edit: TextEdit,
    pub dyna_expr: TextEdit, pub dyna_a: f64, pub dyna_playing: bool, pub dyna_editing: bool,
    pub rec_expr: TextEdit, pub rec_a0: f64, pub rec_editing: bool, pub rec_show_table: bool,
    pub eact_lines: Vec<String>, pub eact_row: usize, pub eact_edit: TextEdit, pub eact_editing: bool,
    pub prog_lines: Vec<String>, pub prog_row: usize, pub prog_out: Vec<String>, pub prog_running: bool,
    pub prog_edit: TextEdit, pub prog_editing: bool,
    pub sys_tab: usize,
}

impl Default for ExtrasState {
    fn default() -> Self {
        let mut sheet_cells: [[String; 4]; 8] = Default::default();
        sheet_cells[0][0] = "10".into(); sheet_cells[1][0] = "20".into();
        sheet_cells[2][0] = "30".into(); sheet_cells[3][0] = "=SUM(A1:A3)".into();
        sheet_cells[0][1] = "=A1*2".into(); sheet_cells[1][1] = "=A2*2".into();
        Self {
            sheet_cells, sheet_r: 0, sheet_c: 0, sheet_editing: false, sheet_edit: TextEdit::default(),
            dyna_expr: TextEdit::from_str("A*sin(X)"), dyna_a: 1.0, dyna_playing: true, dyna_editing: false,
            rec_expr: TextEdit::from_str("2*A+1"), rec_a0: 1.0, rec_editing: false, rec_show_table: true,
            eact_lines: vec!["2+3*4".into(), "sin(30)+cos(60)".into(), "1⌟3+1⌟6".into()],
            eact_row: 0, eact_edit: TextEdit::default(), eact_editing: false,
            prog_lines: vec!["0→S".into(), "For 1→I To 5".into(), "S+I→S".into(), "Next".into(), "S".into()],
            prog_row: 0, prog_out: Vec::new(), prog_running: false, prog_edit: TextEdit::default(), prog_editing: false,
            sys_tab: 0,
        }
    }
}
