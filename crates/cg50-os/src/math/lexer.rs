#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Num(f64, Option<i128>),
    Ident(String),
    Plus, Minus, Mul, Div, Pow, Frac,
    FracOpen, FracWhole, FracBar, FracClose,
    LParen, RParen, Comma, Arrow, Bang, Sq, Cube, Inv,
}

pub fn tokenize(input: &str) -> Result<Vec<Token>, &'static str> {
    let chars: Vec<char> = input.chars().collect();
    let (mut i, mut out) = (0usize, Vec::new());
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() { i += 1; continue; }
        if ch.is_ascii_digit() || ch == '.' {
            let start = i;
            let mut has_dot = ch == '.';
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_digit() || (!has_dot && chars[i] == '.')) {
                if chars[i] == '.' { has_dot = true; }
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'E' || chars[i] == 'e') && i + 1 < chars.len() {
                let next = chars[i + 1];
                if next.is_ascii_digit() || next == '+' || next == '-' || next == '−' {
                    has_dot = true;
                    i += 1;
                    if chars[i] == '+' || chars[i] == '-' || chars[i] == '−' { i += 1; }
                    while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
                }
            }
            let s: String = chars[start..i].iter().map(|&c| if c == '−' { '-' } else { c }).collect();
            let v: f64 = s.parse().map_err(|_| "Syntax ERROR")?;
            let exact = if !has_dot { s.parse::<i128>().ok() } else { None };
            out.push(Token::Num(v, exact));
            continue;
        }
        if ch.is_ascii_alphabetic() || matches!(ch, 'π' | 'θ' | '√' | '∛' | '∫' | 'Σ') {
            if matches!(ch, 'π' | 'θ' | '√' | '∛' | '∫' | 'Σ') {
                out.push(Token::Ident(ch.to_string()));
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '_' | '⁻' | '¹' | '/')) {
                if chars[i] == '/' && !(start + 1 == i && chars[start] == 'd') { break; }
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            out.push(Token::Ident(word));
            continue;
        }
        match ch {
            '+' => out.push(Token::Plus),
            '-' | '−' => out.push(Token::Minus),
            '*' | '×' => out.push(Token::Mul),
            '/' | '÷' => out.push(Token::Div),
            '^' => out.push(Token::Pow),
            '⌟' => out.push(Token::Frac),
            '⟦' => out.push(Token::FracOpen),
            '⟩' => out.push(Token::FracWhole),
            '⟨' => out.push(Token::FracBar),
            '⟧' => out.push(Token::FracClose),
            '(' => out.push(Token::LParen),
            ')' => out.push(Token::RParen),
            ',' => out.push(Token::Comma),
            '→' => out.push(Token::Arrow),
            '!' => out.push(Token::Bang),
            '²' => out.push(Token::Sq),
            '³' => out.push(Token::Cube),
            '⁻' if i + 1 < chars.len() && chars[i + 1] == '¹' => { out.push(Token::Inv); i += 1; }
            _ => return Err("Syntax ERROR"),
        }
        i += 1;
    }
    Ok(out)
}
