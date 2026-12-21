use sh7305_core::KeyId;

pub fn key_to_token(key: KeyId, shift: bool, alpha: bool) -> Option<&'static str> {
    if alpha {
        return match key {
            KeyId::Square => Some("r"), KeyId::Power => Some("θ"),
            KeyId::Xot => Some("A"), KeyId::Log => Some("B"), KeyId::Ln => Some("C"),
            KeyId::Sin => Some("D"), KeyId::Cos => Some("E"), KeyId::Tan => Some("F"),
            KeyId::Frac => Some("G"), KeyId::Sd => Some("H"),
            KeyId::LParen => Some("I"), KeyId::RParen => Some("J"),
            KeyId::Comma => Some("K"), KeyId::Arrow => Some("L"),
            KeyId::Key7 => Some("M"), KeyId::Key8 => Some("N"), KeyId::Key9 => Some("O"),
            KeyId::Key4 => Some("P"), KeyId::Key5 => Some("Q"), KeyId::Key6 => Some("R"),
            KeyId::Mul => Some("S"), KeyId::Div => Some("T"),
            KeyId::Key1 => Some("U"), KeyId::Key2 => Some("V"), KeyId::Key3 => Some("W"),
            KeyId::Add => Some("X"), KeyId::Sub => Some("Y"), KeyId::Key0 => Some("Z"),
            KeyId::Dot => Some(" "), KeyId::Exp => Some("\""),
            _ => None,
        };
    }
    if shift {
        return match key {
            KeyId::Square => Some("√("), KeyId::Power => Some("nroot("),
            KeyId::Log => Some("10^("), KeyId::Ln => Some("e^("),
            KeyId::Sin => Some("sin⁻¹("), KeyId::Cos => Some("cos⁻¹("), KeyId::Tan => Some("tan⁻¹("),
            KeyId::LParen => Some("∛("), KeyId::RParen => Some("⁻¹"),
            KeyId::Key0 => Some("i"), KeyId::Dot => Some("="),
            KeyId::Exp => Some("π"), KeyId::Neg => Some("Ans"),
            KeyId::Mul => Some("{"), KeyId::Div => Some("}"),
            KeyId::Add => Some("["), KeyId::Sub => Some("]"),
            KeyId::Key1 => Some("List "), KeyId::Key2 => Some("Mat "),
            _ => None,
        };
    }
    match key {
        KeyId::Key0 => Some("0"), KeyId::Key1 => Some("1"), KeyId::Key2 => Some("2"),
        KeyId::Key3 => Some("3"), KeyId::Key4 => Some("4"), KeyId::Key5 => Some("5"),
        KeyId::Key6 => Some("6"), KeyId::Key7 => Some("7"), KeyId::Key8 => Some("8"),
        KeyId::Key9 => Some("9"), KeyId::Dot => Some("."), KeyId::Exp => Some("E"),
        KeyId::Neg => Some("-"), KeyId::Add => Some("+"), KeyId::Sub => Some("-"),
        KeyId::Mul => Some("×"), KeyId::Div => Some("÷"),
        KeyId::LParen => Some("("), KeyId::RParen => Some(")"),
        KeyId::Comma => Some(","), KeyId::Arrow => Some("→"),
        KeyId::Frac => Some("⌟"), KeyId::Xot => Some("X"),
        KeyId::Square => Some("²"), KeyId::Power => Some("^"),
        KeyId::Log => Some("log("), KeyId::Ln => Some("ln("),
        KeyId::Sin => Some("sin("), KeyId::Cos => Some("cos("), KeyId::Tan => Some("tan("),
        _ => None,
    }
}

pub fn menu_shortcut(key: KeyId) -> Option<usize> {
    match key {
        KeyId::Key1 => Some(0), KeyId::Key2 => Some(1), KeyId::Key3 => Some(2), KeyId::Key4 => Some(3),
        KeyId::Key5 => Some(4), KeyId::Key6 => Some(5), KeyId::Key7 => Some(6), KeyId::Key8 => Some(7),
        KeyId::Key9 => Some(8), KeyId::Xot => Some(9), KeyId::Log => Some(10), KeyId::Ln => Some(11),
        _ => None,
    }
}
