use crate::display::AngleUnit;
use super::funcs::{eval_func, factorial};
use super::lexer::{tokenize, Token};
use super::matrix::Matrix;
use super::ops::{v_add, v_div, v_mul, v_pow, v_sub, val_as_real};
use super::rational::Rational;

#[derive(Debug, Clone, PartialEq)]
pub enum Value { Real(f64), Exact(Rational), Complex(f64, f64), Matrix(Matrix) }

#[derive(Debug, Clone)]
pub struct EvalContext {
    pub vars: [f64; 28],
    pub ans: Value,
    pub matrices: [Matrix; 6],
    pub y_funcs: [String; 6],
    pub angle: AngleUnit,
    pub complex_mode: bool,
}

impl Default for EvalContext {
    fn default() -> Self {
        Self {
            vars: [0.0; 28],
            ans: Value::Exact(Rational::from_int(0)),
            matrices: std::array::from_fn(|_| Matrix::zeros(2, 2)),
            y_funcs: ["0.3X^3-X".into(), "0.25X^2-1".into(), "".into(), "".into(), "".into(), "".into()],
            angle: AngleUnit::Deg,
            complex_mode: false,
        }
    }
}

impl EvalContext {
    pub fn var_index(name: &str) -> Option<usize> {
        let mut chs = name.chars();
        let c = chs.next()?;
        if chs.next().is_some() { return None; }
        match c { 'A'..='Z' => Some((c as u8 - b'A') as usize), 'r' => Some(26), 'θ' => Some(27), _ => None }
    }
}

struct Parser<'a> { toks: Vec<Token>, pos: usize, ctx: &'a EvalContext }

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> { self.toks.get(self.pos) }
    fn next(&mut self) -> Option<Token> { let t = self.toks.get(self.pos).cloned(); if t.is_some() { self.pos += 1; } t }
    fn starts_implicit(tok: &Token) -> bool { matches!(tok, Token::LParen | Token::Ident(_) | Token::Num(_, _) | Token::FracOpen) }

    fn parse_add(&mut self) -> Result<Value, &'static str> {
        let mut v = self.parse_mul()?;
        while let Some(t) = self.peek() {
            match t {
                Token::Plus => { self.pos += 1; v = v_add(v, self.parse_mul()?)?; }
                Token::Minus => { self.pos += 1; v = v_sub(v, self.parse_mul()?)?; }
                _ => break,
            }
        }
        Ok(v)
    }

    fn parse_mul(&mut self) -> Result<Value, &'static str> {
        let mut v = self.parse_unary()?;
        while let Some(t) = self.peek() {
            match t {
                Token::Mul => { self.pos += 1; v = v_mul(v, self.parse_unary()?)?; }
                Token::Div => { self.pos += 1; v = v_div(v, self.parse_unary()?)?; }
                tok if Self::starts_implicit(tok) => { v = v_mul(v, self.parse_unary()?)?; }
                _ => break,
            }
        }
        Ok(v)
    }

    fn parse_unary(&mut self) -> Result<Value, &'static str> {
        match self.peek() {
            Some(Token::Plus) => { self.pos += 1; self.parse_unary() }
            Some(Token::Minus) => { self.pos += 1; v_sub(Value::Exact(Rational::from_int(0)), self.parse_unary()?) }
            _ => self.parse_pow(),
        }
    }

    fn parse_pow(&mut self) -> Result<Value, &'static str> {
        let mut base = self.parse_postfix()?;
        if matches!(self.peek(), Some(Token::Pow)) {
            self.pos += 1;
            let exp = self.parse_unary()?;
            base = v_pow(base, exp, self.ctx.complex_mode)?;
        }
        Ok(base)
    }

    fn parse_postfix(&mut self) -> Result<Value, &'static str> {
        let mut v = self.parse_primary()?;
        loop {
            match self.peek() {
                Some(Token::Sq) => { self.pos += 1; v = v_pow(v, Value::Exact(Rational::from_int(2)), self.ctx.complex_mode)?; }
                Some(Token::Cube) => { self.pos += 1; v = v_pow(v, Value::Exact(Rational::from_int(3)), self.ctx.complex_mode)?; }
                Some(Token::Inv) => {
                    self.pos += 1;
                    v = match v { Value::Matrix(m) => Value::Matrix(m.inverse()?), other => v_div(Value::Exact(Rational::from_int(1)), other)? };
                }
                Some(Token::Bang) => { self.pos += 1; v = Value::Real(factorial(val_as_real(&v)?)?); }
                _ => break,
            }
        }
        Ok(v)
    }

    fn parse_primary(&mut self) -> Result<Value, &'static str> {
        match self.next().ok_or("Syntax ERROR")? {
            Token::Num(f, exact) => {
                let mut val = exact.map(|n| Value::Exact(Rational::from_int(n))).unwrap_or(Value::Real(f));
                if matches!(self.peek(), Some(Token::Frac)) {
                    self.pos += 1;
                    let b = self.parse_primary()?;
                    if matches!(self.peek(), Some(Token::Frac)) {
                        self.pos += 1;
                        let frac = v_div(b, self.parse_primary()?)?;
                        val = if val_as_real(&val)? < 0.0 { v_sub(val, frac)? } else { v_add(val, frac)? };
                    } else { val = v_div(val, b)?; }
                }
                Ok(val)
            }
            Token::LParen => {
                let v = self.parse_add()?;
                if matches!(self.peek(), Some(Token::RParen)) { self.pos += 1; }
                Ok(v)
            }
            Token::FracOpen => self.parse_math_frac(),
            Token::Ident(name) => self.parse_ident(name),
            _ => Err("Syntax ERROR"),
        }
    }

    fn parse_ident(&mut self, name: String) -> Result<Value, &'static str> {
        match name.as_str() {
            "π" | "pi" => return Ok(Value::Real(std::f64::consts::PI)),
            "e" => return Ok(Value::Real(std::f64::consts::E)),
            "i" => return Ok(Value::Complex(0.0, 1.0)),
            "Ans" | "ans" => return Ok(self.ctx.ans.clone()),
            _ => {}
        }
        if name.eq_ignore_ascii_case("Mat") {
            if let Some(Token::Ident(m)) = self.next() {
                if let Some(idx) = m.bytes().next().and_then(|b| b.checked_sub(b'A')).filter(|&k| k < 6) {
                    return Ok(Value::Matrix(self.ctx.matrices[idx as usize].clone()));
                }
            }
            return Err("Syntax ERROR");
        }
        if matches!(self.peek(), Some(Token::LParen)) {
            self.pos += 1;
            let mut args = Vec::new();
            if !matches!(self.peek(), Some(Token::RParen)) {
                loop {
                    args.push(self.parse_add()?);
                    if matches!(self.peek(), Some(Token::Comma)) { self.pos += 1; } else { break; }
                }
            }
            if matches!(self.peek(), Some(Token::RParen)) { self.pos += 1; }
            return eval_func(&name, &args, self.ctx);
        }
        if matches!(name.as_str(), "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sin⁻¹" | "cos⁻¹" | "tan⁻¹" | "log" | "ln" | "sqrt" | "√" | "∛" | "Abs" | "abs" | "sinh" | "cosh" | "tanh") {
            let arg = self.parse_unary()?;
            return eval_func(&name, &[arg], self.ctx);
        }
        if let Some(idx) = EvalContext::var_index(&name) { return Ok(Value::Real(self.ctx.vars[idx])); }
        Err("Syntax ERROR")
    }

    fn parse_math_frac(&mut self) -> Result<Value, &'static str> {
        let first = self.parse_add()?;
        if matches!(self.peek(), Some(Token::FracWhole)) {
            self.pos += 1;
            let num = self.parse_add()?;
            if !matches!(self.peek(), Some(Token::FracBar)) { return Err("Syntax ERROR"); }
            self.pos += 1;
            let den = self.parse_add()?;
            if matches!(self.peek(), Some(Token::FracClose)) { self.pos += 1; }
            let frac = v_div(num, den)?;
            return if val_as_real(&first)? < 0.0 { v_sub(first, frac) } else { v_add(first, frac) };
        }
        if !matches!(self.peek(), Some(Token::FracBar)) { return Err("Syntax ERROR"); }
        self.pos += 1;
        let den = self.parse_add()?;
        if matches!(self.peek(), Some(Token::FracClose)) { self.pos += 1; }
        v_div(first, den)
    }
}

fn eval_calculus(s: &str, ctx: &EvalContext) -> Option<Result<Value, &'static str>> {
    if let Some(rest) = s.strip_prefix("d/dx(").and_then(|t| t.strip_suffix(')')) {
        let (expr, x_str) = rest.rsplit_once(',')?;
        return Some((|| {
            let x0 = val_as_real(&eval_readonly(x_str, ctx)?)?;
            Ok(Value::Real((eval_with_x(expr, x0 + 1e-5, ctx)? - eval_with_x(expr, x0 - 1e-5, ctx)?) / 2e-5))
        })());
    }
    if let Some(rest) = s.strip_prefix("∫(").and_then(|t| t.strip_suffix(')')) {
        let parts: Vec<&str> = rest.split(',').collect();
        if parts.len() == 3 {
            return Some((|| {
                let a = val_as_real(&eval_readonly(parts[1], ctx)?)?;
                let b = val_as_real(&eval_readonly(parts[2], ctx)?)?;
                Ok(Value::Real(super::gsolve::definite_integral(parts[0], a, b, ctx)?))
            })());
        }
    }
    None
}

pub fn eval_expr(input: &str, ctx: &mut EvalContext) -> Result<Value, &'static str> {
    if let Some((expr_part, target)) = input.split_once('→') {
        let v = eval_readonly(expr_part, ctx)?;
        let idx = EvalContext::var_index(target.trim()).ok_or("Syntax ERROR")?;
        ctx.vars[idx] = val_as_real(&v)?;
        ctx.ans = v.clone();
        return Ok(v);
    }
    let v = eval_readonly(input, ctx)?;
    ctx.ans = v.clone();
    Ok(v)
}

pub fn eval_readonly(input: &str, ctx: &EvalContext) -> Result<Value, &'static str> {
    if let Some(res) = eval_calculus(input.trim(), ctx) { return res; }
    let toks = tokenize(input)?;
    if toks.is_empty() { return Err("Syntax ERROR"); }
    let mut p = Parser { toks, pos: 0, ctx };
    let v = p.parse_add()?;
    if p.pos != p.toks.len() { return Err("Syntax ERROR"); }
    Ok(v)
}

pub fn eval_with_x(input: &str, x: f64, ctx: &EvalContext) -> Result<f64, &'static str> {
    let mut local = ctx.clone();
    local.vars[23] = x;
    val_as_real(&eval_readonly(input, &local)?)
}
