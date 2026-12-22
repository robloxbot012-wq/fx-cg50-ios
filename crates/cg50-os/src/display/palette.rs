pub type Rgba = [u8; 4];

pub const WHITE: Rgba = [255, 255, 255, 255];
pub const BLACK: Rgba = [18, 20, 26, 255];
pub const INK_MUTED: Rgba = [92, 102, 120, 255];
pub const STATUS_TOP: Rgba = [246, 250, 255, 255];
pub const STATUS_BOT: Rgba = [212, 227, 248, 255];
pub const STATUS_BORDER: Rgba = [132, 158, 198, 255];
pub const STATUS_SHEEN_TOP: Rgba = [252, 254, 255, 255];
pub const STATUS_SHEEN_MID: Rgba = [232, 241, 253, 255];
pub const STATUS_SHEEN_LO: Rgba = [216, 230, 249, 255];
pub const STATUS_SHEEN_BOT: Rgba = [202, 220, 245, 255];
pub const CASIO_BLUE: Rgba = [18, 86, 196, 255];
pub const CASIO_BLUE_DARK: Rgba = [10, 52, 134, 255];
pub const CASIO_BLUE_DEEP: Rgba = [8, 38, 106, 255];
pub const CASIO_BLUE_SHEEN: Rgba = [58, 132, 236, 255];
pub const CASIO_BLUE_GLOW: Rgba = [132, 192, 255, 255];
pub const CASIO_BLUE_LIGHT: Rgba = [224, 238, 255, 255];
pub const CASIO_RED: Rgba = [214, 38, 38, 255];
pub const CASIO_GREEN: Rgba = [22, 146, 56, 255];
pub const CASIO_MAGENTA: Rgba = [174, 34, 162, 255];
pub const CASIO_ORANGE: Rgba = [226, 114, 16, 255];
pub const CASIO_CYAN: Rgba = [14, 148, 176, 255];
pub const SHIFT_YELLOW: Rgba = [242, 194, 18, 255];
pub const ALPHA_RED: Rgba = [212, 42, 42, 255];
pub const SOFTKEY_TOP: Rgba = [250, 251, 254, 255];
pub const SOFTKEY_BOT: Rgba = [220, 226, 236, 255];
pub const SOFTKEY_BORDER: Rgba = [110, 122, 142, 255];
pub const SOFTKEY_DARK: Rgba = [30, 40, 58, 255];
pub const FOLDER_TOP: Rgba = [244, 249, 255, 255];
pub const FOLDER_BOT: Rgba = [194, 214, 244, 255];
pub const GRID_LIGHT: Rgba = [224, 230, 240, 255];
pub const AXIS_GRAY: Rgba = [86, 96, 114, 255];
pub const ROW_ALT: Rgba = [244, 247, 252, 255];
pub const CARD_BORDER: Rgba = [184, 194, 212, 255];
pub const CARD_SHADOW: Rgba = [198, 208, 224, 255];
pub const MENU_BG_TOP: Rgba = [248, 251, 255, 255];
pub const MENU_BG_BOT: Rgba = [228, 237, 250, 255];

pub const GRAPH_COLORS: [Rgba; 6] = [
    CASIO_BLUE,
    CASIO_RED,
    CASIO_GREEN,
    CASIO_MAGENTA,
    BLACK,
    CASIO_ORANGE,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AngleUnit {
    Deg,
    Rad,
    Gra,
}

impl AngleUnit {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Deg => "Deg",
            Self::Rad => "Rad",
            Self::Gra => "Gra",
        }
    }

    pub fn to_radians(self, x: f64) -> f64 {
        match self {
            Self::Deg => x.to_radians(),
            Self::Rad => x,
            Self::Gra => x * (core::f64::consts::PI / 200.0),
        }
    }

    pub fn from_radians(self, r: f64) -> f64 {
        match self {
            Self::Deg => r.to_degrees(),
            Self::Rad => r,
            Self::Gra => r * (200.0 / core::f64::consts::PI),
        }
    }
}
