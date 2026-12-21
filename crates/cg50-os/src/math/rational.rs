#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rational {
    pub num: i128,
    pub den: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 { let t = a % b; a = b; b = t; }
    if a == 0 { 1 } else { a }
}

impl Rational {
    pub fn new(num: i128, den: i128) -> Option<Self> {
        if den == 0 { return None; }
        let (n, d) = if den < 0 { (num.checked_neg()?, den.checked_neg()?) } else { (num, den) };
        let g = gcd(n, d);
        Some(Self { num: n / g, den: d / g })
    }

    pub fn from_int(n: i128) -> Self { Self { num: n, den: 1 } }
    pub fn to_f64(self) -> f64 { (self.num as f64) / (self.den as f64) }

    pub fn add(self, r: Self) -> Option<Self> {
        Self::new(self.num.checked_mul(r.den)?.checked_add(r.num.checked_mul(self.den)?)?, self.den.checked_mul(r.den)?)
    }
    pub fn sub(self, r: Self) -> Option<Self> {
        Self::new(self.num.checked_mul(r.den)?.checked_sub(r.num.checked_mul(self.den)?)?, self.den.checked_mul(r.den)?)
    }
    pub fn mul(self, r: Self) -> Option<Self> {
        Self::new(self.num.checked_mul(r.num)?, self.den.checked_mul(r.den)?)
    }
    pub fn div(self, r: Self) -> Option<Self> {
        if r.num == 0 { return None; }
        Self::new(self.num.checked_mul(r.den)?, self.den.checked_mul(r.num)?)
    }

    pub fn from_f64_approx(val: f64, max_den: i128) -> Option<Self> {
        if !val.is_finite() || val.abs() > 1e12 { return None; }
        let sign = if val < 0.0 { -1 } else { 1 };
        let mut x = val.abs();
        let (mut p0, mut q0, mut p1, mut q1) = (0i128, 1i128, 1i128, 0i128);
        for _ in 0..24 {
            let a = x.floor() as i128;
            let p2 = a.checked_mul(p1)?.checked_add(p0)?;
            let q2 = a.checked_mul(q1)?.checked_add(q0)?;
            if q2 > max_den { break; }
            p0 = p1; q0 = q1; p1 = p2; q1 = q2;
            let frac = x - (a as f64);
            if frac < 1e-11 { break; }
            x = 1.0 / frac;
        }
        if q1 == 0 { return None; }
        let approx = (sign as f64) * (p1 as f64) / (q1 as f64);
        if (approx - val).abs() < 1e-9 * val.abs().max(1.0) { Self::new(sign * p1, q1) } else { None }
    }

    pub fn format_casio(self, mixed: bool) -> String {
        if self.den == 1 { return self.num.to_string(); }
        if mixed && self.num.abs() > self.den {
            format!("{}⌟{}⌟{}", self.num / self.den, (self.num % self.den).abs(), self.den)
        } else {
            format!("{}⌟{}", self.num, self.den)
        }
    }
}
