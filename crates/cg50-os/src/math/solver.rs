use super::eval::{eval_with_x, EvalContext};

pub fn solve_linear_system(a_in: &[Vec<f64>], b_in: &[f64]) -> Result<Vec<f64>, &'static str> {
    let n = b_in.len();
    if n == 0 || a_in.len() != n || a_in.iter().any(|r| r.len() != n) { return Err("Dimension ERROR"); }
    let mut m: Vec<Vec<f64>> = (0..n).map(|i| { let mut r = a_in[i].clone(); r.push(b_in[i]); r }).collect();
    for i in 0..n {
        let piv = (i..n).max_by(|&r1, &r2| m[r1][i].abs().total_cmp(&m[r2][i].abs())).unwrap();
        if m[piv][i].abs() < 1e-12 { return Err("No Solution"); }
        m.swap(i, piv);
        let d = m[i][i];
        for c in i..=n { m[i][c] /= d; }
        for r in 0..n { if r != i { let f = m[r][i]; for c in i..=n { m[r][c] -= f * m[i][c]; } } }
    }
    Ok((0..n).map(|i| m[i][n]).collect())
}

fn c_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }
fn c_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let d = b.0 * b.0 + b.1 * b.1;
    if d < 1e-30 { (0.0, 0.0) } else { ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d) }
}

pub fn solve_polynomial(coeffs: &[f64]) -> Result<Vec<(f64, f64)>, &'static str> {
    let first = coeffs.iter().position(|&c| c.abs() > 1e-12).ok_or("Math ERROR")?;
    let p: Vec<f64> = coeffs[first..].iter().map(|&c| c / coeffs[first]).collect();
    let deg = p.len().saturating_sub(1);
    if deg == 0 { return Err("Math ERROR"); }
    if deg == 1 { return Ok(vec![(-p[1], 0.0)]); }
    if deg == 2 {
        let disc = p[1] * p[1] - 4.0 * p[2];
        return Ok(if disc >= 0.0 {
            let s = disc.sqrt();
            vec![((-p[1] + s) * 0.5, 0.0), ((-p[1] - s) * 0.5, 0.0)]
        } else {
            let s = (-disc).sqrt() * 0.5;
            vec![(-p[1] * 0.5, s), (-p[1] * 0.5, -s)]
        });
    }
    let mut roots: Vec<(f64, f64)> = (0..deg).map(|k| {
        let a = std::f64::consts::TAU * (k as f64) / (deg as f64) + 0.37;
        (1.3 * a.cos(), 1.3 * a.sin())
    }).collect();
    for _ in 0..160 {
        let mut max_step = 0.0f64;
        for i in 0..deg {
            let z = roots[i];
            let mut val = (1.0, 0.0);
            for &c in &p[1..] { let t = c_mul(val, z); val = (t.0 + c, t.1); }
            let mut den = (1.0, 0.0);
            for j in 0..deg { if i != j { den = c_mul(den, (z.0 - roots[j].0, z.1 - roots[j].1)); } }
            let step = c_div(val, den);
            roots[i] = (z.0 - step.0, z.1 - step.1);
            max_step = max_step.max(step.0.hypot(step.1));
        }
        if max_step < 1e-12 { break; }
    }
    for r in &mut roots { if r.1.abs() < 1e-7 { r.1 = 0.0; } }
    roots.sort_by(|a, b| a.1.abs().total_cmp(&b.1.abs()).then_with(|| b.0.total_cmp(&a.0)));
    Ok(roots)
}

pub fn solve_numeric(expr: &str, guess: f64, ctx: &EvalContext) -> Result<f64, &'static str> {
    let f = |x: f64| -> Result<f64, &'static str> {
        if let Some((l, r)) = expr.split_once('=') { Ok(eval_with_x(l, x, ctx)? - eval_with_x(r, x, ctx)?) } else { eval_with_x(expr, x, ctx) }
    };
    let mut x = guess;
    for _ in 0..64 {
        let y = f(x)?;
        if !y.is_finite() { return Err("Math ERROR"); }
        if y.abs() < 1e-11 { return Ok(x); }
        let h = (1e-6 * x.abs()).max(1e-6);
        let dy = (f(x + h)? - f(x - h)?) / (2.0 * h);
        if !dy.is_finite() || dy.abs() < 1e-14 { x += 0.13; continue; }
        let step = (y / dy).clamp(-1e3, 1e3);
        x -= step;
        if step.abs() < 1e-11 { return Ok(x); }
    }
    if f(x)?.abs() < 1e-5 { Ok(x) } else { Err("Not Found") }
}
