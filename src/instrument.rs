//! What the market quotes, and the payments behind it.
//!
//! An instrument is a name, as in `SEK STIBOR-3M 5Y`. From the name and the conventions come its payments, and
//! a price is a sum over payments. There is no other pricing code for swaps.

use crate::{
    calendar::{Calendar, DayCount, Tenor, add_business_days, adjust, schedule, third_wednesday},
    conventions::{Conventions, conventions},
};
use anyhow::{Context, Result, bail};
use jiff::civil::Date;
use std::{fmt, str::FromStr};

const MONTHS: [&str; 12] =
    ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];

/// The name of a curve: `SEK SWESTR` grows with that rate, and `SEK/EUR` discounts kronor that are secured by euros.
pub type CurveName = String;

/// One payment. In units of the traded amount, it is
/// `known + quoted × rate + growing.amount × (discount(from) / discount(to) − 1)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Payment {
    pub on: Date,
    pub discount: CurveName,
    pub known: f64,
    pub quoted: f64,
    pub growing: Option<Growing>,
    /// In the second currency of the instrument.
    pub foreign: bool,
}

/// The interest of a floating rate over a period.
#[derive(Clone, Debug, PartialEq)]
pub struct Growing {
    pub curve: CurveName,
    pub from: Date,
    pub to: Date,
    pub amount: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// The rate itself: overnight, or for its own months.
    Fixing,
    /// Fixed against floating.
    Swap(Tenor),
    /// A fixed rate for one period from a third Wednesday (a forward rate agreement).
    Forward { year: i16, month: i8 },
    /// A term rate against the overnight rate plus the quoted spread.
    Basis(Tenor),
    /// The overnight rate plus the quoted spread, against the overnight rate of another currency.
    Currency(Tenor, String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    pub currency: String,
    /// The floating rate. For an exchange of currencies, the overnight rate.
    pub rate: String,
    pub kind: Kind,
}

impl fmt::Display for Tenor {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Self::Days(days) if days % 7 == 0 => write!(f, "{}W", days / 7),
            Self::Days(days) => write!(f, "{days}D"),
            Self::Months(months) if months % 12 == 0 => write!(f, "{}Y", months / 12),
            Self::Months(months) => write!(f, "{months}M"),
            Self::Until(day) => write!(f, "{day}"),
        }
    }
}

impl fmt::Display for Instrument {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Self { currency, rate, kind } = self;
        match kind {
            Kind::Fixing => write!(f, "{currency} {rate}"),
            Kind::Swap(tenor) => write!(f, "{currency} {rate} {tenor}"),
            Kind::Forward { year, month } => {
                write!(f, "{currency} {rate} {}{:02}", MONTHS[*month as usize - 1], year % 100)
            }
            Kind::Basis(tenor) => write!(f, "{currency} {rate}/{} {tenor}", self.overnight()),
            Kind::Currency(tenor, other) => write!(f, "{currency}/{other} {tenor}"),
        }
    }
}

impl FromStr for Instrument {
    type Err = anyhow::Error;

    fn from_str(name: &str) -> Result<Self> {
        parse(name).with_context(|| format!("\"{name}\" is not an instrument"))
    }
}

fn parse(name: &str) -> Result<Instrument> {
    let words: Vec<_> = name.split_whitespace().collect();
    let term = |text: &str| -> Result<Tenor> { text.parse() };
    let (currency, rate, kind) = match words[..] {
        [pair, tenor] if pair.contains('/') => {
            let (currency, other) = pair.split_once('/').unwrap_or_default();
            conventions(other)?;
            if currency == other {
                bail!("the two currencies are the same");
            }
            let own = conventions(currency)?.overnight.name.clone();
            (currency, own, Kind::Currency(term(tenor)?, other.to_string()))
        }
        [currency, rate] => (currency, rate.to_string(), Kind::Fixing),
        [currency, rates, tenor] if rates.contains('/') => {
            let (rate, overnight) = rates.split_once('/').unwrap_or_default();
            let expected = &conventions(currency)?.overnight.name;
            if overnight != expected || rate == expected {
                bail!("a basis swap is a term rate against {expected}, such as STIBOR-3M/{expected}");
            }
            (currency, rate.to_string(), Kind::Basis(term(tenor)?))
        }
        [currency, rate, when] => {
            let month = when.get(..3).and_then(|text| MONTHS.iter().position(|month| *month == text));
            let kind = match month {
                Some(month) => {
                    let year: u8 = when[3..].parse().context("a month is written as MAR27")?;
                    Kind::Forward { year: 2000 + i16::from(year), month: month as i8 + 1 }
                }
                None => Kind::Swap(term(when)?),
            };
            (currency, rate.to_string(), kind)
        }
        _ => bail!("expected a currency, a rate and a term, as in SEK STIBOR-3M 5Y"),
    };
    let market = conventions(currency)?;
    let overnight = rate == market.overnight.name;
    if !overnight && !market.term.iter().any(|term| term.name == rate) {
        let names: Vec<_> = market.term.iter().map(|term| term.name.as_str()).collect();
        bail!("the rates in {currency} are {} and {}", market.overnight.name, names.join(", "));
    }
    match kind {
        Kind::Forward { .. } if overnight => bail!("a forward rate agreement needs a term rate"),
        Kind::Forward { year, .. } if year > 2090 => bail!("the year is too late"),
        Kind::Swap(Tenor::Days(_) | Tenor::Months(..12))
        | Kind::Basis(Tenor::Days(_) | Tenor::Months(..12))
            if !overnight =>
        {
            bail!("the shortest swap on a term rate is that of one year")
        }
        _ => {}
    }
    Ok(Instrument { currency: currency.to_string(), rate, kind })
}

impl Instrument {
    pub fn conventions(&self) -> &'static Conventions {
        conventions(&self.currency).expect("checked when the name was read")
    }

    fn overnight(&self) -> &'static str {
        &self.conventions().overnight.name
    }

    fn on_overnight(&self) -> bool {
        self.rate == self.overnight()
    }

    /// How much one unit of the number in a file is: rates are in percent, spreads in hundredths of a percent.
    pub fn unit(&self) -> f64 {
        if matches!(self.kind, Kind::Basis(_) | Kind::Currency(..)) { 1e-4 } else { 1e-2 }
    }

    /// The curve of the floating rate.
    pub fn curve(&self) -> CurveName {
        match &self.kind {
            Kind::Currency(_, other) => format!("{}/{other}", self.currency),
            _ => format!("{} {}", self.currency, self.rate),
        }
    }

    /// The first day of interest for a trade on this day.
    pub fn start(&self, today: Date) -> Date {
        let market = self.conventions();
        match &self.kind {
            Kind::Fixing if self.on_overnight() => add_business_days(today, 0, &[market.calendar]),
            Kind::Forward { year, month } => adjust(third_wednesday(*year, *month), &[market.calendar]),
            Kind::Currency(_, other) => {
                let calendars = [market.calendar, conventions(other).expect("checked").calendar];
                add_business_days(today, market.spot, &calendars)
            }
            _ => add_business_days(today, market.spot, &[market.calendar]),
        }
    }

    /// The payments of someone who receives the quoted rate and pays the floating one, for one unit of money.
    /// `discount` is the curve on which the currency discounts.
    pub fn payments(&self, start: Date, discount: &str) -> Vec<Payment> {
        let market = self.conventions();
        let calendars = [market.calendar];
        let own = self.curve();
        match &self.kind {
            Kind::Fixing => {
                let end = if self.on_overnight() {
                    add_business_days(start, 1, &calendars)
                } else {
                    adjust(Tenor::Months(self.months()).after(start), &calendars)
                };
                self.single(start, end)
            }
            Kind::Forward { year, month } => {
                let later = i32::from(*month) - 1 + self.months();
                let end = third_wednesday(year + (later / 12) as i16, (later % 12) as i8 + 1);
                self.single(start, adjust(end, &calendars))
            }
            Kind::Swap(tenor) if self.on_overnight() => {
                let overnight = &market.overnight;
                schedule(start, tenor.after(start), 12, &calendars)
                    .windows(2)
                    .map(|period| Payment {
                        on: add_business_days(period[1], overnight.delay, &calendars),
                        discount: discount.into(),
                        known: 0.0,
                        quoted: overnight.count.years(period[0], period[1]),
                        growing: Some(growing(&own, period, -1.0)),
                        foreign: false,
                    })
                    .collect()
            }
            Kind::Swap(tenor) => {
                let end = tenor.after(start);
                let mut payments = fixed(start, end, 12, market.fixed, &calendars, discount);
                payments.extend(floating(start, end, self.months(), &calendars, &own, discount, -1.0));
                payments
            }
            Kind::Basis(tenor) => {
                let end = tenor.after(start);
                let overnight = format!("{} {}", self.currency, market.overnight.name);
                let mut payments = fixed(start, end, 3, market.overnight.count, &calendars, discount);
                payments.extend(floating(start, end, 3, &calendars, &overnight, discount, 1.0));
                payments.extend(floating(start, end, self.months(), &calendars, &own, discount, -1.0));
                payments
            }
            Kind::Currency(tenor, other) => {
                let foreign = conventions(other).expect("checked when the name was read");
                let calendars = [market.calendar, foreign.calendar];
                let end = tenor.after(start);
                let ours = format!("{} {}", self.currency, market.overnight.name);
                let theirs = format!("{other} {}", foreign.overnight.name);
                let mut payments = fixed(start, end, 3, market.overnight.count, &calendars, &own);
                payments.extend(floating(start, end, 3, &calendars, &ours, &own, 1.0));
                payments.extend(principal(start, adjust(end, &calendars), &own, 1.0, false));
                let mut other = floating(start, end, 3, &calendars, &theirs, &theirs, -1.0);
                other.iter_mut().for_each(|payment| payment.foreign = true);
                payments.extend(other);
                payments.extend(principal(start, adjust(end, &calendars), &theirs, -1.0, true));
                payments
            }
        }
    }

    /// Months of the term rate.
    fn months(&self) -> i32 {
        let terms = &self.conventions().term;
        terms.iter().find(|term| term.name == self.rate).map_or(0, |term| term.months)
    }

    /// One period, discounted with its own curve, so that the fair rate is the rate of the period.
    fn single(&self, start: Date, end: Date) -> Vec<Payment> {
        let market = self.conventions();
        let count = market
            .term
            .iter()
            .find(|term| term.name == self.rate)
            .map_or(market.overnight.count, |term| term.count);
        let own = self.curve();
        vec![Payment {
            on: end,
            discount: own.clone(),
            known: 0.0,
            quoted: count.years(start, end),
            growing: Some(growing(&own, &[start, end], -1.0)),
            foreign: false,
        }]
    }
}

fn growing(curve: &str, period: &[Date], amount: f64) -> Growing {
    Growing { curve: curve.into(), from: period[0], to: period[1], amount }
}

fn fixed(
    start: Date,
    end: Date,
    months: i32,
    count: DayCount,
    on: &[Calendar],
    discount: &str,
) -> Vec<Payment> {
    let payment = |period: &[Date]| Payment {
        on: period[1],
        discount: discount.into(),
        known: 0.0,
        quoted: count.years(period[0], period[1]),
        growing: None,
        foreign: false,
    };
    schedule(start, end, months, on).windows(2).map(payment).collect()
}

fn floating(
    start: Date,
    end: Date,
    months: i32,
    on: &[Calendar],
    curve: &str,
    discount: &str,
    amount: f64,
) -> Vec<Payment> {
    let payment = |period: &[Date]| Payment {
        on: period[1],
        discount: discount.into(),
        known: 0.0,
        quoted: 0.0,
        growing: Some(growing(curve, period, amount)),
        foreign: false,
    };
    schedule(start, end, months, on).windows(2).map(payment).collect()
}

/// The amount itself, lent at the start and paid back at the end.
fn principal(start: Date, end: Date, discount: &str, amount: f64, foreign: bool) -> [Payment; 2] {
    [(start, -amount), (end, amount)].map(|(on, known)| Payment {
        on,
        discount: discount.into(),
        known,
        quoted: 0.0,
        growing: None,
        foreign,
    })
}
