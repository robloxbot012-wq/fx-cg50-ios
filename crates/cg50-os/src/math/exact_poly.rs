use super::exact_surd::{exact_real_math, format_complex_dec, format_rational_math, format_surd_term, gcd_i128, split_square_factor, ExactRoot};
use super::format::{format_f64, DisplayFormat};
use super::rational::Rational;
use super::solver::solve_polynomial;

fn exact_imag_str(k: i128, d: i128, q: i128) -> String {
    if d == 1 {
        if q == 1 { if k == 1 { "i".into() } else { format!("{k}i") } }
        else { format!("⟦{k}⟨{q}⟧i") }
    } else {
        let top = format_surd_term(k, d);
        if q == 1 { format!("{top}i") } else { format!("⟦{top}⟨{q}⟧i") }
    }
}

pub fn solve_polynomial_exact(coeffs: &[f64], mixed: bool, fmt: DisplayFormat) -> Result<Vec<ExactRoot>, &'static str> {
    let first = coeffs.iter().position(|&c| c.abs() > 1e-12).ok_or("Math ERROR")?;
    let trimmed = &coeffs[first..];
    if trimmed.len() == 3 {
        if let Some(roots) = try_exact_quadratic(trimmed[0], trimmed[1], trimmed[2], mixed, fmt) {
            return Ok(roots);
        }
    }
    let raw = solve_polynomial(coeffs)?;
    Ok(raw.into_iter().map(|(re, im)| exact_root_from_f64(re, im, mixed, fmt)).collect())
}

fn try_exact_quadratic(a: f64, b: f64, c: f64, mixed: bool, fmt: DisplayFormat) -> Option<Vec<ExactRoot>> {
    let (ra, rb, rc) = (Rational::from_f64_approx(a, 100)?, Rational::from_f64_approx(b, 100)?, Rational::from_f64_approx(c, 100)?);
    let l1 = ra.den / gcd_i128(ra.den, rb.den) * rb.den;
    let lcm = l1 / gcd_i128(l1, rc.den) * rc.den;
    let (mut ia, mut ib, mut ic) = (ra.num * (lcm / ra.den), rb.num * (lcm / rb.den), rc.num * (lcm / rc.den));
    if ia == 0 { return None; }
    if ia < 0 { ia = -ia; ib = -ib; ic = -ic; }
    let disc = ib.checked_mul(ib)?.checked_sub(4i128.checked_mul(ia)?.checked_mul(ic)?)?;
    let den2 = 2 * ia;
    if disc == 0 {
        let r = Rational::new(-ib, den2)?;
        return Some(vec![ExactRoot { re: r.to_f64(), im: 0.0, math_str: format_rational_math(r, mixed), dec_str: format_f64(r.to_f64(), fmt) }]);
    }
    let (k, d) = split_square_factor(disc.abs());
    if disc > 0 {
        if d == 1 {
            let r1 = Rational::new(-ib + k, den2)?;
            let r2 = Rational::new(-ib - k, den2)?;
            return Some(vec![
                ExactRoot { re: r1.to_f64(), im: 0.0, math_str: format_rational_math(r1, mixed), dec_str: format_f64(r1.to_f64(), fmt) },
                ExactRoot { re: r2.to_f64(), im: 0.0, math_str: format_rational_math(r2, mixed), dec_str: format_f64(r2.to_f64(), fmt) },
            ]);
        }
        let g = gcd_i128(gcd_i128(ib, k), den2);
        let (p, ks, q) = (-ib / g, k / g, den2 / g);
        let surd = format_surd_term(ks, d);
        let mk = |plus: bool| -> String {
            let sgn = if plus { "+" } else { "-" };
            if p == 0 {
                let lead = if plus { "" } else { "-" };
                if q == 1 { format!("{lead}{surd}") } else { format!("{lead}⟦{surd}⟨{q}⟧") }
            } else if q == 1 { format!("{p}{sgn}{surd}") } else { format!("⟦{p}{sgn}{surd}⟨{q}⟧") }
        };
        let (x1, x2) = ((-ib as f64 + (disc as f64).sqrt()) / (den2 as f64), (-ib as f64 - (disc as f64).sqrt()) / (den2 as f64));
        return Some(vec![
            ExactRoot { re: x1, im: 0.0, math_str: mk(true), dec_str: format_f64(x1, fmt) },
            ExactRoot { re: x2, im: 0.0, math_str: mk(false), dec_str: format_f64(x2, fmt) },
        ]);
    }
    let re_r = Rational::new(-ib, den2)?;
    let gi = gcd_i128(k, den2);
    let im_s = exact_imag_str(k / gi, d, den2 / gi);
    let re_s = if re_r.num == 0 { String::new() } else { format_rational_math(re_r, mixed) };
    let (re_f, im_f) = (re_r.to_f64(), ((-disc) as f64).sqrt() / (den2 as f64));
    let m1 = if re_s.is_empty() { im_s.clone() } else { format!("{re_s}+{im_s}") };
    let m2 = if re_s.is_empty() { format!("-{im_s}") } else { format!("{re_s}-{im_s}") };
    Some(vec![
        ExactRoot { re: re_f, im: im_f, math_str: m1, dec_str: format_complex_dec(re_f, im_f, fmt) },
        ExactRoot { re: re_f, im: -im_f, math_str: m2, dec_str: format_complex_dec(re_f, -im_f, fmt) },
    ])
}

pub fn exact_root_from_f64(re: f64, im: f64, mixed: bool, fmt: DisplayFormat) -> ExactRoot {
    let dec = format_complex_dec(re, im, fmt);
    if im.abs() < 1e-10 {
        let ms = exact_real_math(re, mixed).unwrap_or_else(|| dec.clone());
        return ExactRoot { re, im: 0.0, math_str: ms, dec_str: dec };
    }
    let re_m = if re.abs() < 1e-10 { String::new() } else { exact_real_math(re, mixed).unwrap_or_else(|| format_f64(re, fmt)) };
    let im_m = exact_real_math(im.abs(), false).unwrap_or_else(|| format_f64(im.abs(), fmt));
    let ip = if im_m == "1" { "i".into() } else { format!("{im_m}i") };
    let ms = if re_m.is_empty() { if im < 0.0 { format!("-{ip}") } else { ip } }
    else { format!("{re_m}{}{ip}", if im < 0.0 { "-" } else { "+" }) };
    ExactRoot { re, im, math_str: ms, dec_str: dec }
}
