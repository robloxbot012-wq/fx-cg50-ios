use super::canvas::{Canvas, ClipRect};
use super::icon_art::draw_art;
use super::palette::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppId {
    RunMatrix = 0,
    Statistics = 1,
    EActivity = 2,
    Spreadsheet = 3,
    Graph = 4,
    DynaGraph = 5,
    Table = 6,
    Recursion = 7,
    ConicGraphs = 8,
    Equation = 9,
    Program = 10,
    System = 11,
}

impl AppId {
    pub const ALL: [Self; 12] = [
        Self::RunMatrix, Self::Statistics, Self::EActivity, Self::Spreadsheet,
        Self::Graph, Self::DynaGraph, Self::Table, Self::Recursion,
        Self::ConicGraphs, Self::Equation, Self::Program, Self::System,
    ];

    pub fn from_u8(v: u8) -> Self {
        Self::ALL.get(v as usize).copied().unwrap_or(Self::RunMatrix)
    }

    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::RunMatrix => "1", Self::Statistics => "2", Self::EActivity => "3",
            Self::Spreadsheet => "4", Self::Graph => "5", Self::DynaGraph => "6",
            Self::Table => "7", Self::Recursion => "8", Self::ConicGraphs => "9",
            Self::Equation => "A", Self::Program => "B", Self::System => "C",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::RunMatrix => "Run-Matrix", Self::Statistics => "Statistics",
            Self::EActivity => "eActivity", Self::Spreadsheet => "S-Sheet",
            Self::Graph => "Graph", Self::DynaGraph => "Dyna Graph",
            Self::Table => "Table", Self::Recursion => "Recursion",
            Self::ConicGraphs => "Conic", Self::Equation => "Equation",
            Self::Program => "Program", Self::System => "System",
        }
    }
}

pub fn draw_app_icon(c: &mut Canvas, app: AppId, x: i32, y: i32, selected: bool) {
    let (w, h) = (84, 48);
    if selected {
        c.fill_vgradient(x, y, w, h, CASIO_BLUE, CASIO_BLUE_DARK);
        c.stroke_rect(x, y, w, h, BLACK);
        c.stroke_rect(x + 1, y + 1, w - 2, h - 2, [110, 170, 255, 255]);
    } else {
        c.fill_vgradient(x, y, w, h, WHITE, ROW_ALT);
        c.stroke_rect(x, y, w, h, CARD_BORDER);
        c.fill_rect(x + 1, y + h - 1, w - 2, 1, SOFTKEY_BORDER);
    }
    let (ix, iy) = (x + 14, y + 5);
    c.fill_rect(ix, iy, 44, 27, WHITE);
    c.stroke_rect(ix, iy, 44, 27, if selected { CASIO_BLUE_LIGHT } else { CARD_BORDER });
    let clip = ClipRect { x0: ix + 1, y0: iy + 1, x1: ix + 43, y1: iy + 26 };
    draw_art(c, app, ix, iy, clip);
    // Authentic Casio fx-CG50 upper-right shortcut badge
    let bx = x + w - 16;
    c.fill_rect(bx, y + 4, 12, 12, if selected { SHIFT_YELLOW } else { ROW_ALT });
    c.stroke_rect(bx, y + 4, 12, 12, if selected { BLACK } else { CARD_BORDER });
    c.draw_text(bx + 3, y + 6, app.shortcut(), if selected { BLACK } else { CASIO_BLUE_DARK }, 1);
    c.draw_text_centered(x + w / 2, y + 36, app.title(), if selected { WHITE } else { BLACK }, 1);
}
