//! Numbers that carry their derivatives, so that a price formula also gives its sensitivities.

use std::ops::{Add, Div, Mul, Neg, Sub};

/// What the formulas need from a number: `f64` for a price, [`Dual`] for a price with its derivatives.
pub trait Real:
    Clone
    + From<f64>
    + Neg<Output = Self>
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Mul<f64, Output = Self>
{
    fn value(&self) -> f64;
    fn exp(self) -> Self;
}

impl Real for f64 {
    fn value(&self) -> f64 {
        *self
    }
    fn exp(self) -> f64 {
        f64::exp(self)
    }
}

/// A value and its derivative in each unknown of the curves. No derivatives at all means a constant.
#[derive(Clone, Debug)]
pub struct Dual {
    pub value: f64,
    pub slopes: Vec<f64>,
}

impl Dual {
    /// The unknown number `index` of `count`.
    pub fn unknown(value: f64, index: usize, count: usize) -> Self {
        let mut slopes = vec![0.0; count];
        slopes[index] = 1.0;
        Self { value, slopes }
    }

    /// The chain rule for a function of two numbers with these partial derivatives.
    fn chain(value: f64, mut a: Self, da: f64, b: Self, db: f64) -> Self {
        if a.slopes.is_empty() {
            return Self { value, slopes: b.slopes.into_iter().map(|slope| slope * db).collect() };
        }
        a.slopes.iter_mut().for_each(|slope| *slope *= da);
        a.slopes.iter_mut().zip(&b.slopes).for_each(|(slope, other)| *slope += other * db);
        Self { value, slopes: a.slopes }
    }

    fn scale(mut self, value: f64, by: f64) -> Self {
        self.slopes.iter_mut().for_each(|slope| *slope *= by);
        Self { value, slopes: self.slopes }
    }
}

impl From<f64> for Dual {
    fn from(value: f64) -> Self {
        Self { value, slopes: Vec::new() }
    }
}

impl Real for Dual {
    fn value(&self) -> f64 {
        self.value
    }
    fn exp(self) -> Self {
        let value = self.value.exp();
        self.scale(value, value)
    }
}

impl Neg for Dual {
    type Output = Self;
    fn neg(self) -> Self {
        let value = -self.value;
        self.scale(value, -1.0)
    }
}

impl Add for Dual {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::chain(self.value + other.value, self, 1.0, other, 1.0)
    }
}

impl Sub for Dual {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::chain(self.value - other.value, self, 1.0, other, -1.0)
    }
}

impl Mul for Dual {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        let (a, b) = (self.value, other.value);
        Self::chain(a * b, self, b, other, a)
    }
}

impl Div for Dual {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        let (a, b) = (self.value, other.value);
        Self::chain(a / b, self, 1.0 / b, other, -a / (b * b))
    }
}

impl Mul<f64> for Dual {
    type Output = Self;
    fn mul(self, by: f64) -> Self {
        let value = self.value * by;
        self.scale(value, by)
    }
}
