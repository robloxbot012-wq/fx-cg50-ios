use super::eval::{eval_with_x, EvalContext, Value};
use super::ops::{val_as_complex, val_as_real};

pub fn factorial(n: f64) -> Result<f64, &'static str> {
    if !n.is_finite() || n < 0.0 || n > 170.0 || n.fract().abs() > 1e-9 { return Err("Ma ERROR"); }
    let mut acc = 1.0f64;
    for k in 2..=(n.round() as u64) { acc *= k as f64; }
    Ok(acc)
}

pub fn eval_func(name: &str, args: &[Value], ctx: &EvalContext) -> Result<Value, &'static str> {
    let a0 = || args.first().ok_or("Argument ERROR");
    let r0 = || val_as_real(a0()?);
    let ang = ctx.angle;
    match name.to_ascii_lowercase().as_str() {
        "sin" => Ok(Value::Real(ang.to_radians(r0()?).sin())),
        "cos" => Ok(Value::Real(ang.to_radians(r0()?).cos())),
        "tan" => { let rad = ang.to_radians(r0()?); if rad.cos().abs() < 1e-12 { return Err("Ma ERROR"); } Ok(Value::Real(rad.tan())) }
        "asin" | "sin⁻¹" => { let x = r0()?; if x.abs() > 1.0 { return Err("Ma ERROR"); } Ok(Value::Real(ang.from_radians(x.asin()))) }
        "acos" | "cos⁻¹" => { let x = r0()?; if x.abs() > 1.0 { return Err("Ma ERROR"); } Ok(Value::Real(ang.from_radians(x.acos()))) }
        "atan" | "tan⁻¹" => Ok(Value::Real(ang.from_radians(r0()?.atan()))),
        "sinh" => Ok(Value::Real(r0()?.sinh())),
        "cosh" => Ok(Value::Real(r0()?.cosh())),
        "tanh" => Ok(Value::Real(r0()?.tanh())),
        "log" => { let x = r0()?; if x <= 0.0 { return Err("Ma ERROR"); } Ok(Value::Real(x.log10())) }
        "ln" => { let x = r0()?; if x <= 0.0 { return Err("Ma ERROR"); } Ok(Value::Real(x.ln())) }
        "exp" => Ok(Value::Real(r0()?.exp())),
        "logab" => {
            if args.len() != 2 { return Err("Argument ERROR"); }
            let (b, x) = (val_as_real(&args[0])?, val_as_real(&args[1])?);
            if b <= 0.0 || (b - 1.0).abs() < 1e-12 || x <= 0.0 { return Err("Ma ERROR"); }
            Ok(Value::Real(x.ln() / b.ln()))
        }
        "sqrt" | "√" => {
            let (re, im) = val_as_complex(a0()?)?;
            if im.abs() < 1e-12 && re >= 0.0 { Ok(Value::Real(re.sqrt())) }
            else if ctx.complex_mode || im.abs() >= 1e-12 {
                let r = re.hypot(im);
                let u = ((r + re) * 0.5).max(0.0).sqrt();
                let v = ((r - re) * 0.5).max(0.0).sqrt() * if im < 0.0 { -1.0 } else { 1.0 };
                Ok(Value::Complex(u, v))
            } else { Err("Non-Real ERROR") }
        }
        "cbrt" | "∛" => Ok(Value::Real(r0()?.cbrt())),
        "nroot" => {
            if args.len() != 2 { return Err("Argument ERROR"); }
            let (n, x) = (val_as_real(&args[0])?, val_as_real(&args[1])?);
            if n == 0.0 { return Err("Ma ERROR"); }
            if x < 0.0 && (n.round() as i64) % 2 != 0 { Ok(Value::Real(-(-x).powf(1.0 / n))) }
            else if x < 0.0 { Err("Non-Real ERROR") } else { Ok(Value::Real(x.powf(1.0 / n))) }
        }
        "abs" => { let (re, im) = val_as_complex(a0()?)?; Ok(Value::Real(re.hypot(im))) }
        "int" => Ok(Value::Real(r0()?.trunc())),
        "intg" => Ok(Value::Real(r0()?.floor())),
        "frac" => Ok(Value::Real(r0()?.fract())),
        "rnd" => Ok(Value::Real(r0()?.round())),
        "npr" => {
            if args.len() != 2 { return Err("Argument ERROR"); }
            let (n, r) = (val_as_real(&args[0])?, val_as_real(&args[1])?);
            if r < 0.0 || r > n { return Err("Ma ERROR"); }
            Ok(Value::Real(factorial(n)? / factorial(n - r)?))
        }
        "ncr" => {
            if args.len() != 2 { return Err("Argument ERROR"); }
            let (n, r) = (val_as_real(&args[0])?, val_as_real(&args[1])?);
            if r < 0.0 || r > n { return Err("Ma ERROR"); }
            Ok(Value::Real(factorial(n)? / (factorial(r)? * factorial(n - r)?)))
        }
        "det" => match a0()? { Value::Matrix(m) => Ok(Value::Real(m.det()?)), _ => Err("Argument ERROR") },
        "trn" => match a0()? { Value::Matrix(m) => Ok(Value::Matrix(m.transpose())), _ => Err("Argument ERROR") },
        _ if name.len() == 2 && (name.starts_with('Y') || name.starts_with('y')) => {
            let idx = name.as_bytes()[1].wrapping_sub(b'1') as usize;
            if idx < 6 { Ok(Value::Real(eval_with_x(&ctx.y_funcs[idx], r0()?, ctx)?)) } else { Err("Syntax ERROR") }
        }
        _ => Err("Syntax ERROR"),
    }
}
