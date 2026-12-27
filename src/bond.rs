//! Swedish government and covered bonds, as the market quotes them: by yield.
//!
//! Prices are for an amount of 100 and include accrued interest, unless they are called clean.

use crate::{
    calendar::{Calendar, DayCount, add_business_days, adjust, days, days_30e, schedule},
    curve::Curve,
    market::Market,
    real::Real,
};
use anyhow::{Result, bail};
use jiff::{ToSpan, civil::Date};
use serde::{Deserialize, Serialize};

const CALENDAR: [Calendar; 1] = [Calendar::Sweden];
/// Business days between a trade and its payment.
const SETTLEMENT: i32 = 2;

/// A bond in kronor with a fixed coupon once a year.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bond {
    #[serde(default)]
    pub name: String,
    /// In percent of the amount.
    pub coupon: f64,
    pub maturity: Date,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Price {
    pub settlement: Date,
    pub clean: f64,
    pub accrued: f64,
    /// What the buyer pays, for an amount of 100.
    pub dirty: f64,
    /// In percent.
    #[serde(rename = "yield")]
    pub percent: f64,
    /// How much of its price the bond loses, in percent, when the yield rises by one point.
    pub duration: f64,
    pub convexity: f64,
}

impl Price {
    /// What the buyer of an amount pays, in whole kronor. The clean price is rounded to three decimals first.
    pub fn pays(&self, amount: f64) -> f64 {
        (((self.clean * 1000.0).round() / 1000.0 + self.accrued) * amount / 100.0).round()
    }
}

/// What a bond pays more than the swap market, in hundredths of a percent.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Spreads {
    /// The yield less the rate of a swap that ends on the same day.
    pub swap: f64,
    /// Over the floating rate, for someone who buys the bond at 100 together with a swap of its coupons.
    pub asset_swap: f64,
    /// The shift of the whole overnight curve that gives the price of the bond.
    pub curve: f64,
}

impl Bond {
    /// Coupon days after the settlement. The days of the contract, also when banks are closed.
    fn coupons(&self, settlement: Date) -> Result<Vec<Date>> {
        if settlement >= self.maturity {
            bail!("the bond ends on {}, before the settlement on {settlement}", self.maturity);
        }
        if (self.maturity - settlement).get_days() > 36600 {
            bail!("the maturity {} is too late", self.maturity);
        }
        let mut days: Vec<_> =
            (0i32..).map(|years| self.maturity - years.years()).take_while(|day| *day > settlement).collect();
        days.reverse();
        Ok(days)
    }

    fn payments(&self, settlement: Date) -> Result<impl Iterator<Item = (Date, f64)>> {
        let (coupon, maturity) = (self.coupon, self.maturity);
        let coupons = self.coupons(settlement)?.into_iter();
        Ok(coupons.map(move |day| (day, if day == maturity { 100.0 + coupon } else { coupon })))
    }

    pub fn settlement(trade: Date) -> Date {
        add_business_days(trade, SETTLEMENT, &CALENDAR)
    }

    fn accrued(&self, settlement: Date) -> Result<f64> {
        let next = self.coupons(settlement)?[0];
        Ok(self.coupon * (360 - days_30e(settlement, next)) as f64 / 360.0)
    }

    /// The formula of the Swedish National Debt Office: every payment is discounted with the yield, once for each
    /// year of twelve months of 30 days.
    pub fn from_yield(&self, settlement: Date, percent: f64) -> Result<Price> {
        let growth = 1.0 + percent / 100.0;
        if growth.is_nan() || growth <= 0.0 {
            bail!("a yield of {percent}% has no price");
        }
        let first = days_30e(settlement, self.coupons(settlement)?[0]) as f64 / 360.0;
        let (mut dirty, mut slope, mut bend) = (0.0, 0.0, 0.0);
        for (years, (_, amount)) in self.payments(settlement)?.enumerate() {
            let time = first + years as f64;
            let value = amount * growth.powf(-time);
            dirty += value;
            slope += value * time;
            bend += value * time * (time + 1.0);
        }
        let accrued = self.accrued(settlement)?;
        Ok(Price {
            settlement,
            clean: dirty - accrued,
            accrued,
            dirty,
            percent,
            duration: slope / growth / dirty,
            convexity: bend / (growth * growth) / dirty,
        })
    }

    pub fn from_clean(&self, settlement: Date, clean: f64) -> Result<Price> {
        let mut percent = self.coupon;
        for _ in 0..100 {
            let price = self.from_yield(settlement, percent)?;
            let error = price.clean - clean;
            if error.abs() < 1e-11 * clean.abs().max(1.0) {
                return Ok(price);
            }
            // The price is a convex function of the yield, so a step never goes far past the answer.
            percent = (percent + error / (price.duration * price.dirty) * 100.0).max(percent / 2.0 - 45.0);
        }
        bail!("no yield gives a price of {clean}")
    }

    /// The price on a curve that is shifted up by `spread`, a rate that is compounded all the time.
    pub fn on_curve<T: Real>(&self, settlement: Date, curve: &Curve<T>, spread: f64) -> Result<T> {
        let mut price = T::from(0.0);
        for (day, amount) in self.payments(settlement)? {
            let paid = add_business_days(day, 0, &CALENDAR);
            let years = f64::from(days(settlement, paid)) / 365.0;
            price = price + curve.discount(paid) * (amount * (-spread * years).exp());
        }
        Ok(price / curve.discount(settlement))
    }

    /// The spread at which the curve gives this price.
    pub fn curve_spread(&self, settlement: Date, curve: &Curve<f64>, dirty: f64) -> Result<f64> {
        let mut spread = 0.0;
        for _ in 0..100 {
            let price = self.on_curve(settlement, curve, spread)?;
            if (price - dirty).abs() < 1e-11 * dirty.abs().max(1.0) {
                return Ok(spread);
            }
            let slope = (self.on_curve(settlement, curve, spread + 1e-6)? - price) / 1e-6;
            spread += (dirty - price) / slope;
        }
        bail!("no spread gives a price of {dirty}")
    }

    pub fn spreads(&self, market: &Market, price: &Price) -> Result<Spreads> {
        let settlement = price.settlement;
        let rate = "SEK STIBOR-3M";
        let discount = market.curve(&market.discount_name(rate)?)?;
        let growth = market.curve(rate)?;
        let (mut floating, mut annuity) = (0.0, 0.0);
        for period in schedule(settlement, self.maturity, 3, &CALENDAR).windows(2) {
            let paid = discount.discount(period[1]);
            floating += 100.0 * paid * (growth.discount(period[0]) / growth.discount(period[1]) - 1.0);
            annuity += 100.0 * paid * DayCount::Actual360.years(period[0], period[1]);
        }
        let now = discount.discount(settlement);
        let coupons = self.on_curve(settlement, discount, 0.0)? * now
            - 100.0 * discount.discount(add_business_days(self.maturity, 0, &CALENDAR));
        Ok(Spreads {
            swap: (price.percent - market.fair_rate(&format!("{rate} {}", self.maturity))?) * 100.0,
            asset_swap: ((100.0 - price.dirty) * now + coupons - floating) / annuity * 1e4,
            curve: self.curve_spread(settlement, discount, price.dirty)? * 1e4,
        })
    }
}

/// A bond in kronor that pays STIBOR for three months plus a margin, four times a year.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Floater {
    #[serde(default)]
    pub name: String,
    /// In hundredths of a percent.
    pub margin: f64,
    pub maturity: Date,
    /// The coupon of the current period, with the margin, in percent.
    pub coupon: f64,
}

impl Floater {
    /// The price at which the bond pays STIBOR plus `spread` hundredths of a percent until it ends. `curve` is that
    /// of STIBOR. Returns the price with accrued interest, and the accrued interest.
    pub fn price<T: Real>(&self, settlement: Date, curve: &Curve<T>, spread: f64) -> Result<(T, f64)> {
        if settlement >= self.maturity || (self.maturity - settlement).get_days() > 36600 {
            bail!("the bond ends on {}, and the settlement is on {settlement}", self.maturity);
        }
        let quarters = (0i32..).map(|count| adjust(self.maturity - (count * 3).months(), &CALENDAR));
        let mut dates: Vec<_> = quarters.clone().take_while(|day| *day > settlement).collect();
        dates.extend(quarters.skip(dates.len()).take(1));
        dates.reverse();
        let count = DayCount::Actual360;
        let (margin, spread) = (self.margin / 1e4, spread / 1e4);
        let mut discount = T::from(1.0);
        let mut price = T::from(0.0);
        for (i, period) in dates.windows(2).enumerate() {
            let [from, to] = [period[0].max(settlement), period[1]];
            let interest = curve.discount(from) / curve.discount(to) - T::from(1.0);
            let years = count.years(from, to);
            let coupon = if i == 0 {
                T::from(self.coupon / 100.0 * count.years(period[0], to))
            } else {
                interest.clone() + T::from(margin * years)
            };
            discount = discount / (interest + T::from(1.0 + spread * years));
            price = price + discount.clone() * coupon;
        }
        Ok(((price + discount) * 100.0, self.coupon * count.years(dates[0], settlement)))
    }
}
