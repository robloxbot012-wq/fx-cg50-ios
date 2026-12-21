use super::eval::Value;
use super::rational::Rational;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayFormat {
    Norm1,
    Norm2,
    Fix(u8),
    Sci(u8),
}

impl DisplayFormat {
    pub fn label(self) -> String {
        match self {
            Self::Norm1 => "Norm1".into(),
            Self::Norm2 => "Norm2".into(),
            Self::Fix(n) => format!("Fix{}", n),
            Self::Sci(n) => format!("Sci{}", n),
        }
    }
}

pub fn format_f64(v: f64, fmt: DisplayFormat) -> String {
    if !v.is_finite() { return "Math ERROR".into(); }
    let v = if v.abs() < 1e-13 { 0.0 } else { v };
    match fmt {
        DisplayFormat::Fix(n) => format!("{:.*}", (n as usize).min(9), v),
        DisplayFormat::Sci(n) => format!("{:.*e}", (n as usize).min(9), v).replace('e', "×10^"),
        DisplayFormat::Norm1 | DisplayFormat::Norm2 => {
            let lo = if fmt == DisplayFormat::Norm1 { 1e-2 } else { 1e-9 };
            if v != 0.0 && (v.abs() >= 1e10 || v.abs() < lo) {
                let s = format!("{:.7e}", v);
                let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
                let m = m.trim_end_matches('0').trim_end_matches('.');
                format!("{}×10^{}", m, e)
            } else {
                let s = format!("{:.10}", v);
                let s = s.trim_end_matches('0').trim_end_matches('.');
                if s == "-0" { "0".into() } else { s.into() }
            }
        }
    }
}

pub fn format_value(val: &Value, mixed_frac: bool, force_decimal: bool, fmt: DisplayFormat) -> String {
    match val {
        Value::Exact(r) => {
            if force_decimal || r.den == 1 {
                if r.den == 1 { r.num.to_string() } else { format_f64(r.to_f64(), fmt) }
            } else {
                r.format_casio(mixed_frac)
            }
        }
        Value::Real(x) => {
            if !force_decimal {
                if let Some(r) = Rational::from_f64_approx(*x, 1000) {
                    if r.den > 1 && r.den <= 500 {
                        return r.format_casio(mixed_frac);
                    }
                }
            }
            format_f64(*x, fmt)
        }
        Value::Complex(re, im) => {
            if im.abs() < 1e-12 { return format_f64(*re, fmt); }
            let im_s = format_f64(im.abs(), fmt);
            let i_part = if im_s == "1" { "i".into() } else { format!("{}i", im_s) };
            if re.abs() < 1e-12 {
                if *im < 0.0 { format!("-{}", i_part) } else { i_part }
            } else {
                format!("{}{}{}", format_f64(*re, fmt), if *im < 0.0 { "-" } else { "+" }, i_part)
            }
        }
        Value::Matrix(m) => format!("Mat {}×{}", m.rows, m.cols),
    }
}
