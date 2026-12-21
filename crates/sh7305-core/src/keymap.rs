pub const KEY_COUNT: usize = 50;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyId {
    F1 = 0,
    F2 = 1,
    F3 = 2,
    F4 = 3,
    F5 = 4,
    F6 = 5,
    Shift = 6,
    Optn = 7,
    Vars = 8,
    Menu = 9,
    Left = 10,
    Up = 11,
    Alpha = 12,
    Square = 13,
    Power = 14,
    Exit = 15,
    Down = 16,
    Right = 17,
    Xot = 18,
    Log = 19,
    Ln = 20,
    Sin = 21,
    Cos = 22,
    Tan = 23,
    Frac = 24,
    Sd = 25,
    LParen = 26,
    RParen = 27,
    Comma = 28,
    Arrow = 29,
    Key7 = 30,
    Key8 = 31,
    Key9 = 32,
    Del = 33,
    AcOn = 34,
    Key4 = 35,
    Key5 = 36,
    Key6 = 37,
    Mul = 38,
    Div = 39,
    Key1 = 40,
    Key2 = 41,
    Key3 = 42,
    Add = 43,
    Sub = 44,
    Key0 = 45,
    Dot = 46,
    Exp = 47,
    Neg = 48,
    Exe = 49,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyMatrixSpec {
    pub id: KeyId,
    pub name: &'static str,
    pub row: u8,
    pub col: u8,
}

impl KeyMatrixSpec {
    pub const fn basic_keycode(self) -> u8 {
        (self.col + 1) * 10 + self.row
    }

    pub const fn kiudata_word(self) -> usize {
        (self.row >> 1) as usize
    }

    pub const fn kiudata_bit(self) -> u8 {
        self.col + 8 * (self.row & 1)
    }
}

pub const KEY_TABLE: [KeyMatrixSpec; KEY_COUNT] = [
    KeyMatrixSpec { id: KeyId::F1,     name: "F1",     row: 9, col: 6 },
    KeyMatrixSpec { id: KeyId::F2,     name: "F2",     row: 9, col: 5 },
    KeyMatrixSpec { id: KeyId::F3,     name: "F3",     row: 9, col: 4 },
    KeyMatrixSpec { id: KeyId::F4,     name: "F4",     row: 9, col: 3 },
    KeyMatrixSpec { id: KeyId::F5,     name: "F5",     row: 9, col: 2 },
    KeyMatrixSpec { id: KeyId::F6,     name: "F6",     row: 9, col: 1 },
    KeyMatrixSpec { id: KeyId::Shift,  name: "SHIFT",  row: 8, col: 6 },
    KeyMatrixSpec { id: KeyId::Optn,   name: "OPTN",   row: 8, col: 5 },
    KeyMatrixSpec { id: KeyId::Vars,   name: "VARS",   row: 8, col: 4 },
    KeyMatrixSpec { id: KeyId::Menu,   name: "MENU",   row: 8, col: 3 },
    KeyMatrixSpec { id: KeyId::Left,   name: "LEFT",   row: 8, col: 2 },
    KeyMatrixSpec { id: KeyId::Up,     name: "UP",     row: 8, col: 1 },
    KeyMatrixSpec { id: KeyId::Alpha,  name: "ALPHA",  row: 7, col: 6 },
    KeyMatrixSpec { id: KeyId::Square, name: "SQUARE", row: 7, col: 5 },
    KeyMatrixSpec { id: KeyId::Power,  name: "POWER",  row: 7, col: 4 },
    KeyMatrixSpec { id: KeyId::Exit,   name: "EXIT",   row: 7, col: 3 },
    KeyMatrixSpec { id: KeyId::Down,   name: "DOWN",   row: 7, col: 2 },
    KeyMatrixSpec { id: KeyId::Right,  name: "RIGHT",  row: 7, col: 1 },
    KeyMatrixSpec { id: KeyId::Xot,    name: "XOT",    row: 6, col: 6 },
    KeyMatrixSpec { id: KeyId::Log,    name: "LOG",    row: 6, col: 5 },
    KeyMatrixSpec { id: KeyId::Ln,     name: "LN",     row: 6, col: 4 },
    KeyMatrixSpec { id: KeyId::Sin,    name: "SIN",    row: 6, col: 3 },
    KeyMatrixSpec { id: KeyId::Cos,    name: "COS",    row: 6, col: 2 },
    KeyMatrixSpec { id: KeyId::Tan,    name: "TAN",    row: 6, col: 1 },
    KeyMatrixSpec { id: KeyId::Frac,   name: "FRAC",   row: 5, col: 6 },
    KeyMatrixSpec { id: KeyId::Sd,     name: "SD",     row: 5, col: 5 },
    KeyMatrixSpec { id: KeyId::LParen, name: "LPAREN", row: 5, col: 4 },
    KeyMatrixSpec { id: KeyId::RParen, name: "RPAREN", row: 5, col: 3 },
    KeyMatrixSpec { id: KeyId::Comma,  name: "COMMA",  row: 5, col: 2 },
    KeyMatrixSpec { id: KeyId::Arrow,  name: "ARROW",  row: 5, col: 1 },
    KeyMatrixSpec { id: KeyId::Key7,   name: "KEY_7",  row: 4, col: 6 },
    KeyMatrixSpec { id: KeyId::Key8,   name: "KEY_8",  row: 4, col: 5 },
    KeyMatrixSpec { id: KeyId::Key9,   name: "KEY_9",  row: 4, col: 4 },
    KeyMatrixSpec { id: KeyId::Del,    name: "DEL",    row: 4, col: 3 },
    KeyMatrixSpec { id: KeyId::AcOn,   name: "AC_ON",  row: 0, col: 0 },
    KeyMatrixSpec { id: KeyId::Key4,   name: "KEY_4",  row: 3, col: 6 },
    KeyMatrixSpec { id: KeyId::Key5,   name: "KEY_5",  row: 3, col: 5 },
    KeyMatrixSpec { id: KeyId::Key6,   name: "KEY_6",  row: 3, col: 4 },
    KeyMatrixSpec { id: KeyId::Mul,    name: "MUL",    row: 3, col: 3 },
    KeyMatrixSpec { id: KeyId::Div,    name: "DIV",    row: 3, col: 2 },
    KeyMatrixSpec { id: KeyId::Key1,   name: "KEY_1",  row: 2, col: 6 },
    KeyMatrixSpec { id: KeyId::Key2,   name: "KEY_2",  row: 2, col: 5 },
    KeyMatrixSpec { id: KeyId::Key3,   name: "KEY_3",  row: 2, col: 4 },
    KeyMatrixSpec { id: KeyId::Add,    name: "ADD",    row: 2, col: 3 },
    KeyMatrixSpec { id: KeyId::Sub,    name: "SUB",    row: 2, col: 2 },
    KeyMatrixSpec { id: KeyId::Key0,   name: "KEY_0",  row: 1, col: 6 },
    KeyMatrixSpec { id: KeyId::Dot,    name: "DOT",    row: 1, col: 5 },
    KeyMatrixSpec { id: KeyId::Exp,    name: "EXP",    row: 1, col: 4 },
    KeyMatrixSpec { id: KeyId::Neg,    name: "NEG",    row: 1, col: 3 },
    KeyMatrixSpec { id: KeyId::Exe,    name: "EXE",    row: 1, col: 2 },
];

impl KeyId {
    pub fn from_u8(raw: u8) -> Option<Self> {
        KEY_TABLE.get(raw as usize).map(|spec| spec.id)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let upper = name.trim().to_ascii_uppercase();
        KEY_TABLE
            .iter()
            .find(|spec| spec.name == upper)
            .map(|spec| spec.id)
    }

    pub const fn spec(self) -> KeyMatrixSpec {
        KEY_TABLE[self as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn key_table_matches_shared_json_bijection() {
        let json = include_str!("../../../shared/keypad-layout.json");
        let mut seen_coords = HashSet::new();
        let mut seen_codes = HashSet::new();

        for (idx, spec) in KEY_TABLE.iter().enumerate() {
            assert_eq!(spec.id as usize, idx);
            assert!(seen_coords.insert((spec.row, spec.col)), "duplicate coord {:?}", spec);
            assert!(
                seen_codes.insert(spec.basic_keycode()),
                "duplicate basic_keycode {:?}",
                spec
            );
            let needle = format!(
                "\"id\": {},  \"name\": \"{}\",  \"row\": {}, \"col\": {}, \"basicKeycode\": {}",
                idx,
                spec.name,
                spec.row,
                spec.col,
                spec.basic_keycode()
            );
            let compact_json: String = json.chars().filter(|c| !c.is_whitespace()).collect();
            let compact_needle: String = needle.chars().filter(|c| !c.is_whitespace()).collect();
            assert!(
                compact_json.contains(&compact_needle),
                "shared/keypad-layout.json mismatch for {:?}",
                spec
            );
        }

        assert_eq!(KeyId::F1.spec().basic_keycode(), 79);
        assert_eq!(KeyId::Shift.spec().basic_keycode(), 78);
        assert_eq!(KeyId::Menu.spec().basic_keycode(), 48);
        assert_eq!(KeyId::Exe.spec().basic_keycode(), 31);
        assert_eq!(KeyId::AcOn.spec().basic_keycode(), 10);
        assert_eq!(KeyId::AcOn.spec().kiudata_word(), 0);
        assert_eq!(KeyId::AcOn.spec().kiudata_bit(), 0);
    }
}
