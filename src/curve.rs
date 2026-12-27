//! A curve says what one krona on a later day is worth today.

use crate::{calendar::days, real::Real};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// What happens between the days that the quotes fix.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// The overnight rate is constant and jumps at the quotes.
    Steps,
    /// The overnight rate moves smoothly: a natural cubic spline through the logarithms of the discount factors.
    #[default]
    Smooth,
}

/// Logarithms of discount factors on some days. The first one is zero, on the day of the market.
#[derive(Clone, Debug)]
pub struct Curve<T> {
    start: Date,
    days: Vec<f64>,
    logs: Vec<T>,
    /// Second derivatives of the spline. Zero everywhere for steps.
    bends: Vec<T>,
}

impl<T: Real> Curve<T> {
    /// `nodes` are the days after `start` whose discount factors have the logarithms `logs`.
    pub fn new(start: Date, nodes: &[Date], logs: &[T], shape: Shape) -> Self {
        let days: Vec<_> =
            std::iter::once(0.0).chain(nodes.iter().map(|&node| days(start, node).into())).collect();
        let logs: Vec<_> = std::iter::once(T::from(0.0)).chain(logs.iter().cloned()).collect();
        let bends = match shape {
            Shape::Steps => vec![T::from(0.0); days.len()],
            Shape::Smooth => bends(&days, &logs),
        };
        Self { start, days, logs, bends }
    }

    /// What one krona on this day is worth on the day of the market. After the last quote, the last overnight rate
    /// stays.
    pub fn discount(&self, day: Date) -> T {
        let x = f64::from(days(self.start, day));
        let last = self.days.len() - 1;
        let i = self.days.partition_point(|&node| node < x).clamp(1, last);
        let h = self.days[i] - self.days[i - 1];
        let (a, b) = (&self.logs[i - 1], &self.logs[i]);
        let (bend_a, bend_b) = (&self.bends[i - 1], &self.bends[i]);
        let log = if x > self.days[last] {
            let slope =
                (b.clone() - a.clone()) * (1.0 / h) + bend_a.clone() * (h / 6.0) + bend_b.clone() * (h / 3.0);
            b.clone() + slope * (x - self.days[last])
        } else {
            let right = (x - self.days[i - 1]) / h;
            let left = 1.0 - right;
            a.clone() * left
                + b.clone() * right
                + bend_a.clone() * ((left.powi(3) - left) * h * h / 6.0)
                + bend_b.clone() * ((right.powi(3) - right) * h * h / 6.0)
        };
        log.exp()
    }
}

/// The second derivatives that make a cubic spline smooth, with none at both ends: a system with three diagonals.
fn bends<T: Real>(x: &[f64], y: &[T]) -> Vec<T> {
    let n = x.len();
    let mut bends = vec![T::from(0.0); n];
    if n < 3 {
        return bends;
    }
    let mut factors = vec![0.0; n];
    for i in 1..n - 1 {
        let (before, after) = (x[i] - x[i - 1], x[i + 1] - x[i]);
        let change = (y[i + 1].clone() - y[i].clone()) * (1.0 / after)
            - (y[i].clone() - y[i - 1].clone()) * (1.0 / before);
        let pivot = 2.0 * (before + after) - before * factors[i - 1];
        factors[i] = after / pivot;
        bends[i] = (change * 6.0 - bends[i - 1].clone() * before) * (1.0 / pivot);
    }
    for i in (1..n - 1).rev() {
        bends[i] = bends[i].clone() - bends[i + 1].clone() * factors[i];
    }
    bends
}
