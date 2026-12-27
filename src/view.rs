//! Curves as points, for charts and tables.

use crate::{calendar::DayCount, conventions::conventions, market::Market};
use anyhow::{Context, Result};
use jiff::{ToSpan, civil::Date};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CurveView {
    pub name: String,
    pub points: Vec<Point>,
}

#[derive(Debug, Serialize)]
pub struct Point {
    pub date: Date,
    pub discount: f64,
    /// The yearly rate from today until this day, compounded once a year, in percent.
    pub zero: f64,
    /// The rate for one night, or for the months of a term rate, that starts on this day, in percent.
    pub forward: f64,
}

impl Market {
    /// The points of a curve every so many months, until `years` from today or the last quote.
    pub fn view(&self, name: &str, step: i32, years: i32) -> Result<CurveView> {
        let curve = self.curve(name)?;
        let end = self.nodes(name).last().context("no quotes")?.min(&(self.date + years.years())).to_owned();
        let (currency, rate) = name.split_once(' ').unwrap_or((name.split('/').next().unwrap_or(name), ""));
        let market = conventions(currency)?;
        let term = market.term.iter().find(|term| term.name == rate);
        let (length, count) =
            term.map_or((1.day(), market.overnight.count), |term| (term.months.months(), term.count));
        let days = (0i32..).map(|i| self.date + (i * step).months()).take_while(|day| *day + length <= end);
        let points = days.map(|date| {
            let (discount, later) = (curve.discount(date), curve.discount(date + length));
            let time = DayCount::Actual365.years(self.date, date).max(1.0 / 365.0);
            let first = if date == self.date { curve.discount(date + 1.day()) } else { discount };
            Point {
                date,
                discount,
                zero: (first.powf(-1.0 / time) - 1.0) * 100.0,
                forward: (discount / later - 1.0) / count.years(date, date + length) * 100.0,
            }
        });
        Ok(CurveView { name: name.to_string(), points: points.collect() })
    }
}
