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

fn stroke_chamfer_rect(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, col: Rgba) {
    c.fill_rect(x + 2, y, w - 4, 1, col);
    c.fill_rect(x + 2, y + h - 1, w - 4, 1, col);
    c.fill_rect(x, y + 2, 1, h - 4, col);
    c.fill_rect(x + w - 1, y + 2, 1, h - 4, col);
    for (px, py) in [
        (x + 1, y + 1), (x + w - 2, y + 1),
        (x + 1, y + h - 2), (x + w - 2, y + h - 2),
    ] {
        c.set_pixel(px, py, col);
    }
}

pub fn draw_app_icon(c: &mut Canvas, app: AppId, x: i32, y: i32, selected: bool) {
    let (w, h) = (84, 48);

    // Subtle skeuomorphic elevation drop shadow
    let shadow = if selected { [152, 174, 210, 255] } else { CARD_SHADOW };
    c.fill_rect(x + 3, y + h, w - 4, 2, shadow);
    c.fill_rect(x + w, y + 3, 2, h - 4, shadow);
    c.set_pixel(x + w - 1, y + h - 1, shadow);

    if selected {
        // Vibrant two-band glossy Casio PRIZM cobalt-blue selection tile
        c.fill_vgradient(x + 2, y + 1, w - 4, 21, CASIO_BLUE_SHEEN, CASIO_BLUE);
        c.fill_vgradient(x + 2, y + 22, w - 4, h - 23, CASIO_BLUE_DARK, CASIO_BLUE_DEEP);
        c.fill_vgradient(x + 1, y + 2, 1, h - 4, CASIO_BLUE_SHEEN, CASIO_BLUE_DEEP);
        c.fill_vgradient(x + w - 2, y + 2, 1, h - 4, CASIO_BLUE_SHEEN, CASIO_BLUE_DEEP);
        // Inner sky-blue glow highlight
        c.fill_rect(x + 2, y + 1, w - 4, 1, CASIO_BLUE_GLOW);
        c.fill_rect(x + 1, y + 2, 1, h - 4, [82, 152, 244, 255]);
        c.fill_rect(x + w - 2, y + 2, 1, h - 4, [24, 78, 174, 255]);
        c.fill_rect(x + 2, y + h - 2, w - 4, 1, [20, 68, 156, 255]);
        stroke_chamfer_rect(c, x, y, w, h, BLACK);
    } else {
        // Crisp glossy pearl-white skeuomorphic Casio tile
        c.fill_vgradient(x + 2, y + 1, w - 4, 22, WHITE, [246, 249, 255, 255]);
        c.fill_vgradient(x + 2, y + 23, w - 4, h - 24, [240, 245, 253, 255], [228, 236, 248, 255]);
        c.fill_vgradient(x + 1, y + 2, 1, h - 4, WHITE, [232, 239, 250, 255]);
        c.fill_vgradient(x + w - 2, y + 2, 1, h - 4, WHITE, [232, 239, 250, 255]);
        c.fill_rect(x + 2, y + 1, w - 4, 1, WHITE);
        stroke_chamfer_rect(c, x, y, w, h, CARD_BORDER);
        c.fill_rect(x + 2, y + h - 1, w - 4, 1, [154, 168, 192, 255]);
    }

    // Centered glossy icon viewport (50 x 29, inner art canvas 48 x 27)
    let (ix, iy, iw, ih) = (x + 17, y + 4, 50, 29);
    c.fill_vgradient(ix + 1, iy + 1, iw - 2, ih - 2, WHITE, [246, 249, 254, 255]);
    let clip = ClipRect { x0: ix + 1, y0: iy + 1, x1: ix + iw - 1, y1: iy + ih - 1 };
    draw_art(c, app, ix, iy, clip);
    c.stroke_rect(ix, iy, iw, ih, if selected { CASIO_BLUE_GLOW } else { [164, 178, 202, 255] });
    // Tiny specular corner dots on viewport border
    c.set_pixel(ix, iy, if selected { CASIO_BLUE_SHEEN } else { WHITE });
    c.set_pixel(ix + iw - 1, iy, if selected { CASIO_BLUE_SHEEN } else { WHITE });

    // Authentic Casio fx-CG50 upper-right shortcut badge (12 x 11)
    let (bx, by, bw, bh) = (x + 69, y + 3, 12, 11);
    if selected {
        c.fill_vgradient(bx + 1, by + 1, bw - 2, bh - 2, [255, 228, 86, 255], SHIFT_YELLOW);
        c.stroke_rect(bx, by, bw, bh, CASIO_BLUE_DEEP);
        c.draw_text(bx + 3, by + 2, app.shortcut(), BLACK, 1);
    } else {
        c.fill_vgradient(bx + 1, by + 1, bw - 2, bh - 2, STATUS_SHEEN_TOP, STATUS_BOT);
        c.stroke_rect(bx, by, bw, bh, STATUS_BORDER);
        c.draw_text(bx + 3, by + 2, app.shortcut(), CASIO_BLUE_DARK, 1);
    }

    // Crisp centered app title along the bottom of the tile
    c.draw_text_centered(x + w / 2, y + 36, app.title(), if selected { WHITE } else { BLACK }, 1);
}
