use super::eval::Value;
use super::rational::Rational;

pub fn val_as_real(v: &Value) -> Result<f64, &'static str> {
    match v {
        Value::Real(x) => Ok(*x),
        Value::Exact(r) => Ok(r.to_f64()),
        Value::Complex(re, im) if im.abs() < 1e-12 => Ok(*re),
        _ => Err("Math ERROR"),
    }
}

pub fn val_as_complex(v: &Value) -> Result<(f64, f64), &'static str> {
    match v {
        Value::Real(x) => Ok((*x, 0.0)),
        Value::Exact(r) => Ok((r.to_f64(), 0.0)),
        Value::Complex(re, im) => Ok((*re, *im)),
        _ => Err("Math ERROR"),
    }
}

pub fn v_add(a: Value, b: Value) -> Result<Value, &'static str> {
    match (a, b) {
        (Value::Exact(x), Value::Exact(y)) => Ok(x.add(y).map(Value::Exact).unwrap_or_else(|| Value::Real(x.to_f64() + y.to_f64()))),
        (Value::Matrix(x), Value::Matrix(y)) => Ok(Value::Matrix(x.add(&y)?)),
        (Value::Complex(ar, ai), y) | (y, Value::Complex(ar, ai)) => { let (br, bi) = val_as_complex(&y)?; Ok(Value::Complex(ar + br, ai + bi)) }
        (x, y) => Ok(Value::Real(val_as_real(&x)? + val_as_real(&y)?)),
    }
}

pub fn v_sub(a: Value, b: Value) -> Result<Value, &'static str> {
    match (a, b) {
        (Value::Exact(x), Value::Exact(y)) => Ok(x.sub(y).map(Value::Exact).unwrap_or_else(|| Value::Real(x.to_f64() - y.to_f64()))),
        (Value::Matrix(x), Value::Matrix(y)) => Ok(Value::Matrix(x.sub(&y)?)),
        (Value::Complex(ar, ai), y) => { let (br, bi) = val_as_complex(&y)?; Ok(Value::Complex(ar - br, ai - bi)) }
        (x, Value::Complex(br, bi)) => { let (ar, ai) = val_as_complex(&x)?; Ok(Value::Complex(ar - br, ai - bi)) }
        (x, y) => Ok(Value::Real(val_as_real(&x)? - val_as_real(&y)?)),
    }
}

pub fn v_mul(a: Value, b: Value) -> Result<Value, &'static str> {
    match (a, b) {
        (Value::Exact(x), Value::Exact(y)) => Ok(x.mul(y).map(Value::Exact).unwrap_or_else(|| Value::Real(x.to_f64() * y.to_f64()))),
        (Value::Matrix(x), Value::Matrix(y)) => Ok(Value::Matrix(x.mul(&y)?)),
        (Value::Matrix(mut m), s) | (s, Value::Matrix(mut m)) => { let k = val_as_real(&s)?; for v in &mut m.data { *v *= k; } Ok(Value::Matrix(m)) }
        (Value::Complex(ar, ai), y) | (y, Value::Complex(ar, ai)) => { let (br, bi) = val_as_complex(&y)?; Ok(Value::Complex(ar * br - ai * bi, ar * bi + ai * br)) }
        (x, y) => Ok(Value::Real(val_as_real(&x)? * val_as_real(&y)?)),
    }
}

pub fn v_div(a: Value, b: Value) -> Result<Value, &'static str> {
    match (a, b) {
        (Value::Exact(x), Value::Exact(y)) => {
            if y.num == 0 { return Err("Ma ERROR"); }
            Ok(x.div(y).map(Value::Exact).unwrap_or_else(|| Value::Real(x.to_f64() / y.to_f64())))
        }
        (Value::Complex(ar, ai), y) => {
            let (br, bi) = val_as_complex(&y)?;
            let d = br * br + bi * bi;
            if d == 0.0 { return Err("Ma ERROR"); }
            Ok(Value::Complex((ar * br + ai * bi) / d, (ai * br - ar * bi) / d))
        }
        (x, Value::Complex(br, bi)) => {
            let (ar, ai) = val_as_complex(&x)?;
            let d = br * br + bi * bi;
            if d == 0.0 { return Err("Ma ERROR"); }
            Ok(Value::Complex((ar * br + ai * bi) / d, (ai * br - ar * bi) / d))
        }
        (x, y) => {
            let d = val_as_real(&y)?;
            if d == 0.0 { return Err("Ma ERROR"); }
            Ok(Value::Real(val_as_real(&x)? / d))
        }
    }
}

pub fn v_pow(a: Value, b: Value, complex_mode: bool) -> Result<Value, &'static str> {
    if let (Value::Exact(x), Value::Exact(y)) = (&a, &b) {
        if y.den == 1 && y.num.abs() <= 20 {
            let e = y.num.unsigned_abs() as u32;
            if let (Some(n), Some(d)) = (x.num.checked_pow(e), x.den.checked_pow(e)) {
                let r = if y.num >= 0 { Rational::new(n, d) } else { Rational::new(d, n) };
                if let Some(r) = r { return Ok(Value::Exact(r)); }
            }
        }
    }
    if matches!(a, Value::Complex(_, _)) || matches!(b, Value::Complex(_, _)) {
        let ((ar, ai), (br, bi)) = (val_as_complex(&a)?, val_as_complex(&b)?);
        let r = ar.hypot(ai);
        if r == 0.0 { return Ok(Value::Complex(0.0, 0.0)); }
        let (th, lr) = (ai.atan2(ar), r.ln());
        let (mag, ang) = ((br * lr - bi * th).exp(), br * th + bi * lr);
        return Ok(Value::Complex(mag * ang.cos(), mag * ang.sin()));
    }
    let (base, exp) = (val_as_real(&a)?, val_as_real(&b)?);
    if base < 0.0 && exp.fract().abs() > 1e-12 {
        if complex_mode { return v_pow(Value::Complex(base, 0.0), Value::Real(exp), true); }
        return Err("Non-Real ERROR");
    }
    let res = base.powf(exp);
    if res.is_finite() { Ok(Value::Real(res)) } else { Err("Ma ERROR") }
}
