use super::format::{format_f64, DisplayFormat};
use super::rational::Rational;

#[derive(Debug, Clone, PartialEq)]
pub struct ExactRoot {
    pub re: f64,
    pub im: f64,
    pub math_str: String,
    pub dec_str: String,
}

pub fn gcd_i128(mut a: i128, mut b: i128) -> i128 {
    a = a.abs(); b = b.abs();
    while b != 0 { let t = a % b; a = b; b = t; }
    if a == 0 { 1 } else { a }
}

pub fn split_square_factor(n: i128) -> (i128, i128) {
    if n <= 1 { return (1, n.max(0)); }
    let (mut k, mut rem) = (1i128, n);
    let mut f = 2i128;
    while f * f <= rem && f <= 10_000 {
        while rem % (f * f) == 0 { k *= f; rem /= f * f; }
        f += if f == 2 { 1 } else { 2 };
    }
    (k, rem)
}

pub fn format_rational_math(r: Rational, mixed: bool) -> String {
    if r.den == 1 { return r.num.to_string(); }
    let sign = if r.num < 0 { "-" } else { "" };
    let an = r.num.abs();
    if mixed && an > r.den {
        format!("{}{}⟦{}⟨{}⟧", sign, an / r.den, an % r.den, r.den)
    } else {
        format!("{}⟦{}⟨{}⟧", sign, an, r.den)
    }
}

pub fn format_surd_term(k: i128, d: i128) -> String {
    if d <= 1 { return k.to_string(); }
    if k == 1 { format!("√{d}") } else { format!("{k}√{d}") }
}

pub fn exact_real_math(val: f64, mixed: bool) -> Option<String> {
    if !val.is_finite() { return None; }
    if val.abs() < 1e-12 { return Some("0".into()); }
    if let Some(r) = Rational::from_f64_approx(val, 1000) {
        if r.den <= 500 { return Some(format_rational_math(r, mixed)); }
    }
    let sign = if val < 0.0 { "-" } else { "" };
    if let Some(r) = Rational::from_f64_approx(val.abs() / std::f64::consts::PI, 24) {
        if r.num > 0 && r.num <= 96 && r.den <= 24 {
            let num_s = if r.num == 1 { "π".into() } else { format!("{}π", r.num) };
            return Some(if r.den == 1 { format!("{sign}{num_s}") } else { format!("{sign}⟦{num_s}⟨{}⟧", r.den) });
        }
    }
    if let Some(sq) = Rational::from_f64_approx(val * val, 256) {
        if sq.num > 0 && sq.num <= 20_000 && sq.den <= 256 {
            let (kn, dn) = split_square_factor(sq.num * sq.den);
            if dn > 1 && dn <= 999 {
                let g = gcd_i128(kn, sq.den);
                let (k, q) = (kn / g, sq.den / g);
                let top = format_surd_term(k, dn);
                return Some(if q == 1 { format!("{sign}{top}") } else { format!("{sign}⟦{top}⟨{q}⟧") });
            }
        }
    }
    None
}

pub fn format_complex_dec(re: f64, im: f64, fmt: DisplayFormat) -> String {
    if im.abs() < 1e-10 { return format_f64(re, fmt); }
    let im_s = format_f64(im.abs(), fmt);
    let ip = if im_s == "1" { "i".into() } else { format!("{im_s}i") };
    if re.abs() < 1e-10 { if im < 0.0 { format!("-{ip}") } else { ip } }
    else { format!("{}{}{}", format_f64(re, fmt), if im < 0.0 { "-" } else { "+" }, ip) }
}
