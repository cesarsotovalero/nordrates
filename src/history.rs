//! Swedish rates at the end of each month, for the mortgage rules. `data/README.md` has the sources.

use crate::mortgage::{Compensation, Mortgage, NEW_RULE, Rates, between};
use anyhow::{Context, Result, bail};
use jiff::{ToSpan, civil::Date};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// One month: pairs of years and percent.
#[derive(Clone, Debug, Serialize)]
pub struct Month {
    pub date: Date,
    pub swaps: Vec<(f64, f64)>,
    pub covered: Vec<(f64, f64)>,
}

/// A mortgage, and the day on which its rate was fixed.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Leaving {
    #[serde(flatten)]
    pub mortgage: Mortgage,
    pub fixed_from: Date,
    /// What rates do after the last month of the data: by how many points they change.
    #[serde(default)]
    pub change: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Left {
    #[serde(flatten)]
    pub compensation: Compensation,
    /// What the law of the day on which the rate was fixed allows.
    pub allowed: f64,
    pub rates: Rates,
    /// The ends of the months whose rates were used.
    pub then: Date,
    pub now: Date,
    pub repaid: Date,
}

static MONTHS: LazyLock<Vec<Month>> =
    LazyLock::new(|| read(include_str!("../data/sweden.csv")).expect("a test reads this file"));

pub fn months() -> &'static [Month] {
    &MONTHS
}

/// The columns are the day, and `swap` or `covered` with a number of years.
fn read(text: &str) -> Result<Vec<Month>> {
    let mut lines = text.lines().filter(|line| !line.starts_with('#'));
    let columns: Vec<_> = lines.next().context("no header")?.split(',').skip(1).collect();
    let month = |line: &str| -> Result<Month> {
        let (date, rest) = line.split_once(',').context("one column only")?;
        let mut month = Month { date: date.parse()?, swaps: Vec::new(), covered: Vec::new() };
        for (column, cell) in columns.iter().zip(rest.split(',')).filter(|(_, cell)| !cell.is_empty()) {
            let (kind, years) = column.split_once('_').context("a column without years")?;
            let rates = if kind == "swap" { &mut month.swaps } else { &mut month.covered };
            rates.push((years.parse()?, cell.parse()?));
        }
        Ok(month)
    };
    lines.map(|line| month(line).with_context(|| line.to_string())).collect()
}

/// The last month that had ended on this day.
fn month(day: Date) -> Result<&'static Month> {
    let ended = MONTHS.iter().rev().find(|month| month.date <= day);
    let first = MONTHS.first().context("no months")?;
    ended.with_context(|| format!("the rates start on {}, after {day}", first.date))
}

impl Leaving {
    /// The compensation with the rates of the month that ended last before each day. The law asks for an average of 20
    /// trading days, which nobody publishes, so this is an estimate.
    pub fn estimate(&self) -> Result<Left> {
        let Self { mortgage, fixed_from, change } = self;
        if mortgage.repaid < *fixed_from {
            bail!("the loan is paid back on {}, before its rate was fixed on {fixed_from}", mortgage.repaid);
        }
        let years = |from: Date| f64::from((mortgage.fixed_until - from).get_days()) / 365.25;
        let (then, now) = (month(*fixed_from)?, month(mortgage.repaid)?);
        let left = years(mortgage.repaid);
        let known = MONTHS.last().is_some_and(|last| mortgage.repaid <= last.date);
        let change = if known { 0.0 } else { *change };
        let rates = Rates {
            swap_then: between(&then.swaps, years(*fixed_from))?,
            swap_now: between(&now.swaps, left)? + change,
            covered_now: between(&now.covered, left)? + change,
        };
        let compensation = mortgage.compensation(&rates)?;
        let allowed = if *fixed_from < NEW_RULE { compensation.old } else { compensation.new };
        Ok(Left { compensation, allowed, rates, then: then.date, now: now.date, repaid: mortgage.repaid })
    }

    /// The same loan, left at the end of each month of its fixed rate.
    pub fn each_month(&self) -> Result<Vec<Left>> {
        let Mortgage { amount, amortisation, fixed_until, repaid, .. } = self.mortgage;
        let ends = (0i32..).map(|count| (self.fixed_from.first_of_month() + count.months()).last_of_month());
        let leave = |end: Date| {
            let mut leaving = self.clone();
            let months = 12 * i32::from(repaid.year() - end.year()) + i32::from(repaid.month() - end.month());
            leaving.mortgage.repaid = end;
            leaving.mortgage.amount = amount + amortisation * f64::from(months) / 12.0;
            leaving.estimate()
        };
        ends.skip_while(|end| *end < self.fixed_from)
            .take_while(|end| *end < fixed_until)
            .map(leave)
            .collect()
    }
}
