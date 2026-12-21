use super::eval::{eval_with_x, EvalContext};

fn refine_root<F: Fn(f64) -> Option<f64>>(f: &F, mut a: f64, mut b: f64) -> Option<f64> {
    let mut fa = f(a)?;
    for _ in 0..44 {
        let m = 0.5 * (a + b);
        let fm = f(m)?;
        if fm.abs() < 1e-12 || (b - a).abs() < 1e-11 { return Some(m); }
        if (fa > 0.0) == (fm > 0.0) { a = m; fa = fm; } else { b = m; }
    }
    Some(0.5 * (a + b))
}

fn push_unique(out: &mut Vec<(f64, f64)>, x: f64, y: f64, tol: f64) {
    if x.is_finite() && y.is_finite() && !out.iter().any(|(ox, _)| (*ox - x).abs() < tol) {
        out.push((x, y));
    }
}

pub fn find_roots(expr: &str, xmin: f64, xmax: f64, ctx: &EvalContext) -> Vec<(f64, f64)> {
    let f = |x: f64| eval_with_x(expr, x, ctx).ok().filter(|v| v.is_finite());
    let (n, mut out, step) = (300usize, Vec::new(), (xmax - xmin) / 300.0);
    let mut prev = (xmin, f(xmin));
    for i in 1..=n {
        let (x, y) = (xmin + step * (i as f64), f(xmin + step * (i as f64)));
        if let (Some(y0), Some(y1)) = (prev.1, y) {
            if y0.abs() < 1e-9 { push_unique(&mut out, prev.0, 0.0, step * 0.5); }
            else if (y0 < 0.0) != (y1 < 0.0) {
                if let Some(rx) = refine_root(&f, prev.0, x) { push_unique(&mut out, rx, 0.0, step * 0.5); }
            }
        }
        prev = (x, y);
    }
    out
}

pub fn find_extrema(expr: &str, xmin: f64, xmax: f64, find_max: bool, ctx: &EvalContext) -> Vec<(f64, f64)> {
    let f = |x: f64| eval_with_x(expr, x, ctx).ok().filter(|v| v.is_finite());
    let (n, mut out, step) = (300usize, Vec::new(), (xmax - xmin) / 300.0);
    let ys: Vec<Option<f64>> = (0..=n).map(|i| f(xmin + step * (i as f64))).collect();
    for i in 1..n {
        let (Some(y0), Some(y1), Some(y2)) = (ys[i - 1], ys[i], ys[i + 1]) else { continue };
        let hit = if find_max { y1 >= y0 && y1 >= y2 && (y1 > y0 || y1 > y2) } else { y1 <= y0 && y1 <= y2 && (y1 < y0 || y1 < y2) };
        if !hit { continue; }
        let (mut a, mut b) = (xmin + step * ((i - 1) as f64), xmin + step * ((i + 1) as f64));
        for _ in 0..34 {
            let (c, d) = (b - 0.618_033_988_75 * (b - a), a + 0.618_033_988_75 * (b - a));
            let (Some(fc), Some(fd)) = (f(c), f(d)) else { break };
            if (find_max && fc < fd) || (!find_max && fc > fd) { a = c; } else { b = d; }
        }
        let mx = 0.5 * (a + b);
        if let Some(my) = f(mx) { push_unique(&mut out, mx, my, step * 0.5); }
    }
    out
}

pub fn find_intersections(e1: &str, e2: &str, xmin: f64, xmax: f64, ctx: &EvalContext) -> Vec<(f64, f64)> {
    let diff = |x: f64| Some(eval_with_x(e1, x, ctx).ok()? - eval_with_x(e2, x, ctx).ok()?).filter(|v| v.is_finite());
    let (n, mut out, step) = (300usize, Vec::new(), (xmax - xmin) / 300.0);
    let mut prev = (xmin, diff(xmin));
    for i in 1..=n {
        let (x, y) = (xmin + step * (i as f64), diff(xmin + step * (i as f64)));
        if let (Some(y0), Some(y1)) = (prev.1, y) {
            if (y0 <= 0.0 && y1 >= 0.0) || (y0 >= 0.0 && y1 <= 0.0) {
                if let Some(ix) = refine_root(&diff, prev.0, x) {
                    if let Ok(iy) = eval_with_x(e1, ix, ctx) { push_unique(&mut out, ix, iy, step * 0.5); }
                }
            }
        }
        prev = (x, y);
    }
    out
}

pub fn definite_integral(expr: &str, a: f64, b: f64, ctx: &EvalContext) -> Result<f64, &'static str> {
    let (n, h) = (128usize, (b - a) / 128.0);
    let mut sum = eval_with_x(expr, a, ctx)? + eval_with_x(expr, b, ctx)?;
    for i in 1..n { sum += (if i % 2 == 0 { 2.0 } else { 4.0 }) * eval_with_x(expr, a + h * (i as f64), ctx)?; }
    Ok(sum * h / 3.0)
}
