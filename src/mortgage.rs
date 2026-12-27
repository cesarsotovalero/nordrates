//! What a bank may ask from someone who leaves a Swedish mortgage before its fixed rate ends
//! ("ränteskillnadsersättning"), under the rule for rates fixed until 30 June 2025 and the rule since then.
//!
//! The method is that of Finansinspektionen, FFFS 2026:32, chapter 4. `docs/mortgages.md` has the sources.

use crate::calendar::days_30e;
use anyhow::{Result, bail};
use jiff::{ToSpan, civil::Date};
use serde::{Deserialize, Serialize};

/// Since this day, the compensation follows the swap rate and no longer the own rate of the customer.
pub const NEW_RULE: Date = jiff::civil::date(2025, 7, 1);
/// What the old rule adds to the rate of covered bonds, in percent.
const ADDED: f64 = 1.0;

/// A mortgage, and a day on which it is paid back.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mortgage {
    /// What is left of the loan on the day it is paid back.
    pub amount: f64,
    /// The rate of the customer, in percent.
    pub rate: f64,
    /// How much the customer pays off in a year.
    #[serde(default)]
    pub amortisation: f64,
    /// Months between payments.
    #[serde(default = "one")]
    pub every: i32,
    pub fixed_until: Date,
    pub repaid: Date,
}

fn one() -> i32 {
    1
}

/// The rates that the two rules compare, in percent.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rates {
    /// The average swap rate when the rate was fixed, for the whole fixed period.
    pub swap_then: f64,
    /// The average swap rate when the loan is paid back, for what is left of the fixed period.
    pub swap_now: f64,
    /// The rate of covered bonds when the loan is paid back, for what is left of the fixed period.
    pub covered_now: f64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Compensation {
    /// For a rate that was fixed until 30 June 2025.
    pub old: f64,
    /// For a rate that was fixed later.
    pub new: f64,
}

struct Payment {
    /// Years of twelve months of 30 days, from the repayment to the payment.
    at: f64,
    /// The length of the period before the payment.
    length: f64,
    /// The loan during that period.
    balance: f64,
    paid_off: f64,
}

impl Mortgage {
    pub fn compensation(&self, rates: &Rates) -> Result<Compensation> {
        let payments = self.payments()?;
        for rate in [self.rate, rates.swap_then, rates.swap_now, rates.covered_now] {
            if !(-20.0..=100.0).contains(&rate) {
                bail!("{rate}% is not a rate in percent");
            }
        }
        // Old: all payments at the rate of covered bonds plus one point, less the loan itself.
        let growth = 1.0 + (rates.covered_now + ADDED) / 100.0;
        let values = payments.iter().map(|payment| {
            let interest = payment.balance * self.rate / 100.0 * payment.length;
            (interest + payment.paid_off) * growth.powf(-payment.at)
        });
        let old = values.sum::<f64>() - self.amount;
        // New: the difference between two swap rates on what is left of the loan, at the later swap rate.
        let (then, now) = (1.0 + rates.swap_then / 100.0, 1.0 + rates.swap_now / 100.0);
        let differences = payments.iter().map(|payment| {
            let difference = then.powf(payment.length) - now.powf(payment.length);
            payment.balance * difference * now.powf(-payment.at)
        });
        Ok(Compensation { old: old.max(0.0), new: differences.sum::<f64>().max(0.0) })
    }

    /// Payments counted back from the last day of the fixed rate. On that day the rest of the loan is due.
    fn payments(&self) -> Result<Vec<Payment>> {
        let Self { amount, amortisation, every, fixed_until, repaid, .. } = *self;
        if !(amount > 0.0 && amount.is_finite()) || !(0.0..=amount * 12.0).contains(&amortisation) {
            bail!("the loan needs an amount, and an amortisation between nothing and the whole loan");
        }
        if ![1, 3, 12].contains(&every) {
            bail!("payments are every month, every 3 months or every 12 months");
        }
        if repaid >= fixed_until || (fixed_until - repaid).get_days() > 36600 {
            bail!("the loan is paid back on {repaid}, but the rate is fixed until {fixed_until}");
        }
        let mut dates: Vec<_> = (0i32..)
            .map(|count| fixed_until - (count * every).months())
            .take_while(|day| *day > repaid)
            .collect();
        dates.reverse();
        let (mut balance, mut before) = (amount, 0.0);
        let mut payments = Vec::with_capacity(dates.len());
        for (i, day) in dates.iter().enumerate() {
            let at = f64::from(days_30e(repaid, *day)) / 360.0;
            let last = i + 1 == dates.len();
            let paid_off = if last { balance } else { (amortisation * f64::from(every) / 12.0).min(balance) };
            payments.push(Payment { at, length: at - before, balance, paid_off });
            balance -= paid_off;
            before = at;
        }
        Ok(payments)
    }
}

/// The swap rate for a number of years between those that are quoted, as Finansinspektionen describes it: on a straight
/// line between the nearest two, and past the last one, the last one. `rates` are pairs of years and percent.
pub fn between(rates: &[(f64, f64)], years: f64) -> Result<f64> {
    let after = rates.iter().position(|rate| rate.0 >= years);
    match (after, rates) {
        (_, []) => bail!("there are no rates"),
        (Some(0), [first, ..]) => Ok(first.1),
        (None, [.., last]) => Ok(last.1),
        (Some(i), _) => {
            let ((a, low), (b, high)) = (rates[i - 1], rates[i]);
            Ok(low + (high - low) * (years - a) / (b - a))
        }
    }
}
