use super::solver::solve_linear_system;

#[derive(Debug, Clone, Copy)]
pub struct OneVarStats {
    pub n: usize,
    pub mean: f64,
    pub sum_x: f64,
    pub sum_x2: f64,
    pub sigma_x: f64,
    pub s_x: f64,
    pub min_x: f64,
    pub q1: f64,
    pub med: f64,
    pub q3: f64,
    pub max_x: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct LinearReg { pub a: f64, pub b: f64, pub r: f64, pub r2: f64 }

#[derive(Debug, Clone, Copy)]
pub struct QuadReg { pub a: f64, pub b: f64, pub c: f64, pub r2: f64 }

fn median_sorted(s: &[f64]) -> f64 {
    let n = s.len();
    if n == 0 { 0.0 } else if n % 2 == 1 { s[n / 2] } else { 0.5 * (s[n / 2 - 1] + s[n / 2]) }
}

pub fn compute_one_var(xs: &[f64]) -> Result<OneVarStats, &'static str> {
    if xs.is_empty() { return Err("Condition ERROR"); }
    let (n, nf) = (xs.len(), xs.len() as f64);
    let sum_x: f64 = xs.iter().sum();
    let sum_x2: f64 = xs.iter().map(|x| x * x).sum();
    let mean = sum_x / nf;
    let var_pop = ((sum_x2 / nf) - mean * mean).max(0.0);
    let var_smp = if n > 1 { (sum_x2 - sum_x * sum_x / nf).max(0.0) / ((n - 1) as f64) } else { 0.0 };
    let mut sorted = xs.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    Ok(OneVarStats {
        n, mean, sum_x, sum_x2, sigma_x: var_pop.sqrt(), s_x: var_smp.sqrt(),
        min_x: sorted[0], q1: median_sorted(&sorted[..n / 2]),
        med: median_sorted(&sorted), q3: median_sorted(&sorted[(n + 1) / 2..]), max_x: sorted[n - 1],
    })
}

pub fn compute_linear_reg(xs: &[f64], ys: &[f64]) -> Result<LinearReg, &'static str> {
    let n = xs.len().min(ys.len());
    if n < 2 { return Err("Dimension ERROR"); }
    let nf = n as f64;
    let (mut sx, mut sy, mut sx2, mut sy2, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        sx += xs[i]; sy += ys[i]; sx2 += xs[i] * xs[i]; sy2 += ys[i] * ys[i]; sxy += xs[i] * ys[i];
    }
    let den = nf * sx2 - sx * sx;
    if den.abs() < 1e-12 { return Err("Math ERROR"); }
    let a = (nf * sxy - sx * sy) / den;
    let b = (sy - a * sx) / nf;
    let r_den = ((nf * sx2 - sx * sx) * (nf * sy2 - sy * sy)).max(0.0).sqrt();
    let r = if r_den > 1e-12 { (nf * sxy - sx * sy) / r_den } else { 0.0 };
    Ok(LinearReg { a, b, r, r2: r * r })
}

pub fn compute_quad_reg(xs: &[f64], ys: &[f64]) -> Result<QuadReg, &'static str> {
    let n = xs.len().min(ys.len());
    if n < 3 { return Err("Dimension ERROR"); }
    let s0 = n as f64;
    let (mut s1, mut s2, mut s3, mut s4, mut sy, mut sxy, mut sx2y) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        let (x, x2) = (xs[i], xs[i] * xs[i]);
        s1 += x; s2 += x2; s3 += x2 * x; s4 += x2 * x2;
        sy += ys[i]; sxy += x * ys[i]; sx2y += x2 * ys[i];
    }
    let sol = solve_linear_system(&[vec![s4, s3, s2], vec![s3, s2, s1], vec![s2, s1, s0]], &[sx2y, sxy, sy])?;
    let (a, b, c) = (sol[0], sol[1], sol[2]);
    let mean_y = sy / s0;
    let ss_tot: f64 = ys[..n].iter().map(|y| (y - mean_y).powi(2)).sum();
    let ss_res: f64 = (0..n).map(|i| (ys[i] - (a * xs[i] * xs[i] + b * xs[i] + c)).powi(2)).sum();
    Ok(QuadReg { a, b, c, r2: if ss_tot > 1e-12 { (1.0 - ss_res / ss_tot).clamp(0.0, 1.0) } else { 1.0 } })
}
