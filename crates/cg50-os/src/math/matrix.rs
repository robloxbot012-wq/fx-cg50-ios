#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>,
}

impl Matrix {
    pub fn zeros(rows: usize, cols: usize) -> Self { Self { rows, cols, data: vec![0.0; rows * cols] } }
    pub fn get(&self, r: usize, c: usize) -> f64 { self.data[r * self.cols + c] }
    pub fn set(&mut self, r: usize, c: usize, v: f64) { self.data[r * self.cols + c] = v; }

    pub fn add(&self, o: &Self) -> Result<Self, &'static str> {
        if self.rows != o.rows || self.cols != o.cols { return Err("Dimension ERROR"); }
        Ok(Self { rows: self.rows, cols: self.cols, data: self.data.iter().zip(&o.data).map(|(a, b)| a + b).collect() })
    }
    pub fn sub(&self, o: &Self) -> Result<Self, &'static str> {
        if self.rows != o.rows || self.cols != o.cols { return Err("Dimension ERROR"); }
        Ok(Self { rows: self.rows, cols: self.cols, data: self.data.iter().zip(&o.data).map(|(a, b)| a - b).collect() })
    }
    pub fn mul(&self, o: &Self) -> Result<Self, &'static str> {
        if self.cols != o.rows { return Err("Dimension ERROR"); }
        let mut out = Self::zeros(self.rows, o.cols);
        for r in 0..self.rows {
            for c in 0..o.cols {
                out.set(r, c, (0..self.cols).map(|k| self.get(r, k) * o.get(k, c)).sum());
            }
        }
        Ok(out)
    }
    pub fn transpose(&self) -> Self {
        let mut out = Self::zeros(self.cols, self.rows);
        for r in 0..self.rows { for c in 0..self.cols { out.set(c, r, self.get(r, c)); } }
        out
    }
    pub fn det(&self) -> Result<f64, &'static str> {
        if self.rows != self.cols || self.rows == 0 { return Err("Dimension ERROR"); }
        let (n, mut a, mut det) = (self.rows, self.clone(), 1.0);
        for i in 0..n {
            let piv = (i..n).max_by(|&r1, &r2| a.get(r1, i).abs().total_cmp(&a.get(r2, i).abs())).unwrap();
            if a.get(piv, i).abs() < 1e-12 { return Ok(0.0); }
            if piv != i {
                for c in 0..n { let t = a.get(i, c); a.set(i, c, a.get(piv, c)); a.set(piv, c, t); }
                det = -det;
            }
            let d = a.get(i, i); det *= d;
            for r in (i + 1)..n {
                let f = a.get(r, i) / d;
                for c in i..n { a.set(r, c, a.get(r, c) - f * a.get(i, c)); }
            }
        }
        Ok(det)
    }
    pub fn inverse(&self) -> Result<Self, &'static str> {
        if self.rows != self.cols || self.rows == 0 { return Err("Dimension ERROR"); }
        let (n, mut aug) = (self.rows, Self::zeros(self.rows, self.rows * 2));
        for r in 0..n { for c in 0..n { aug.set(r, c, self.get(r, c)); } aug.set(r, n + r, 1.0); }
        for i in 0..n {
            let piv = (i..n).max_by(|&r1, &r2| aug.get(r1, i).abs().total_cmp(&aug.get(r2, i).abs())).unwrap();
            if aug.get(piv, i).abs() < 1e-12 { return Err("Math ERROR"); }
            if piv != i { for c in 0..(2 * n) { let t = aug.get(i, c); aug.set(i, c, aug.get(piv, c)); aug.set(piv, c, t); } }
            let d = aug.get(i, i);
            for c in 0..(2 * n) { aug.set(i, c, aug.get(i, c) / d); }
            for r in 0..n { if r != i { let f = aug.get(r, i); for c in 0..(2 * n) { aug.set(r, c, aug.get(r, c) - f * aug.get(i, c)); } } }
        }
        let mut out = Self::zeros(n, n);
        for r in 0..n { for c in 0..n { out.set(r, c, aug.get(r, n + c)); } }
        Ok(out)
    }
}
