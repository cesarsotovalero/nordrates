//! The quotes of one day, the curves that agree with all of them at once, and prices and risk from those curves.

use crate::{
    calendar::{add_business_days, days},
    conventions::conventions,
    curve::{Curve, Shape},
    instrument::{CurveName, Growing, Instrument, Kind, Payment},
    real::{Dual, Real},
};
use anyhow::{Context, Result, bail};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A market as it stands in a file.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Quotes {
    #[serde(default)]
    pub name: String,
    pub date: Date,
    #[serde(default)]
    pub shape: Shape,
    /// Rates in percent, spreads in hundredths of a percent, by the name of the instrument.
    pub quotes: BTreeMap<String, f64>,
    /// The price of one unit of the first currency, as in `EUR/SEK = 11.05`.
    #[serde(default)]
    pub exchange: BTreeMap<String, f64>,
    /// Published rates of earlier days, in percent, for contracts that have already started.
    #[serde(default)]
    pub fixings: BTreeMap<String, BTreeMap<Date, f64>>,
}

/// One quote, with its place in the market.
#[derive(Clone, Debug)]
pub struct Quote {
    pub instrument: Instrument,
    /// As a fraction, not in percent.
    pub rate: f64,
    pub payments: Vec<Payment>,
    /// The curve that this quote fixes, and until when.
    pub curve: CurveName,
    pub until: Date,
}

/// Days whose discount factors are unknown, for each curve.
type Layout = Vec<(CurveName, Vec<Date>)>;

pub struct Curves<T> {
    all: Vec<(CurveName, Curve<T>)>,
}

impl<T: Real> Curves<T> {
    fn new(date: Date, layout: &Layout, logs: &[T], shape: Shape) -> Self {
        let mut rest = logs;
        let all = layout.iter().map(|(name, nodes)| {
            let (own, others) = rest.split_at(nodes.len());
            rest = others;
            (name.clone(), Curve::new(date, nodes, own, shape))
        });
        Self { all: all.collect() }
    }

    pub fn get(&self, name: &str) -> &Curve<T> {
        &self.all.iter().find(|curve| curve.0 == name).expect("checked when the market was built").1
    }

    /// What the payments are worth without the quoted rate, and what one unit of the quoted rate is worth.
    /// `exchange` is the value of one unit of the second currency.
    fn value(&self, payments: &[Payment], exchange: &T) -> (T, T) {
        let mut sums = (T::from(0.0), T::from(0.0));
        for payment in payments {
            let mut discount = self.get(&payment.discount).discount(payment.on);
            if payment.foreign {
                discount = discount * exchange.clone();
            }
            if payment.quoted != 0.0 {
                sums.1 = sums.1 + discount.clone() * payment.quoted;
            }
            let mut amount = T::from(payment.known);
            if let Some(Growing { curve, from, to, amount: size }) = &payment.growing {
                let curve = self.get(curve);
                amount = amount + (curve.discount(*from) / curve.discount(*to) - T::from(1.0)) * *size;
            }
            sums.0 = sums.0 + discount * amount;
        }
        sums
    }

    /// One unit of the second currency on the day of the market, when it is worth one on the day `spot`.
    fn exchange(&self, instrument: &Instrument, spot: Date) -> T {
        let Kind::Currency(_, other) = &instrument.kind else { return T::from(1.0) };
        let theirs = format!("{other} {}", conventions(other).expect("checked").overnight.name);
        self.get(&instrument.curve()).discount(spot) / self.get(&theirs).discount(spot)
    }

    /// The rate at which the instrument is worth nothing.
    fn fair(&self, instrument: &Instrument, payments: &[Payment], spot: Date) -> T {
        let (floating, one) = self.value(payments, &self.exchange(instrument, spot));
        -(floating / one)
    }
}

/// A quoted instrument with an own rate, amount and start.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Trade {
    pub instrument: String,
    /// The rate that is received, or paid if the amount is negative. In the unit of the quote.
    pub rate: f64,
    /// Positive to receive the rate, negative to pay it.
    pub amount: f64,
    /// The first day of interest. By default, that of a trade made on the day of the market.
    pub start: Option<Date>,
    /// The agreed price of the second currency. By default, that of the market.
    pub exchange: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Valuation {
    pub value: f64,
    /// The rate at which the trade would be worth nothing, in the unit of the quote.
    pub fair_rate: f64,
    /// What the value gains when one quote rises by a hundredth of a percent, for each quote of the market.
    pub risk: Vec<f64>,
}

pub struct Market {
    pub date: Date,
    pub quotes: Vec<Quote>,
    pub curves: Curves<f64>,
    source: Quotes,
    layout: Layout,
    logs: Vec<f64>,
    /// How much each unknown moves with each quote.
    moves: Vec<Vec<f64>>,
}

impl Market {
    pub fn read(text: &str) -> Result<Self> {
        Self::new(toml::from_str(text)?)
    }

    pub fn new(source: Quotes) -> Result<Self> {
        let date = source.date;
        if !(1990..2100).contains(&date.year()) {
            bail!("the date {date} is out of range");
        }
        let (quotes, layout) = arrange(&source)?;
        let count = quotes.len();
        // Newton's method from a flat market of 2%. The derivatives of every fair rate come with the rate itself.
        let mut logs: Vec<f64> =
            layout.iter().flat_map(|(_, nodes)| nodes).map(|&node| -0.02 * years(date, node)).collect();
        for _ in 0..50 {
            let unknowns: Vec<_> =
                logs.iter().enumerate().map(|(i, &log)| Dual::unknown(log, i, count)).collect();
            let curves = Curves::new(date, &layout, &unknowns, source.shape);
            let (mut errors, mut slopes) = (Vec::with_capacity(count), Vec::with_capacity(count));
            for quote in &quotes {
                let fair = curves.fair(&quote.instrument, &quote.payments, quote.instrument.start(date));
                errors.push(fair.value - quote.rate);
                slopes.push(fair.slopes);
            }
            let moves = invert(slopes).context("the quotes contradict each other")?;
            let largest = errors.iter().fold(0.0, |largest: f64, error| largest.max(error.abs()));
            if largest.is_nan() {
                break;
            }
            if largest < 1e-13 {
                let curves = Curves::new(date, &layout, &logs, source.shape);
                return Ok(Self { date, quotes, curves, source, layout, logs, moves });
            }
            for (log, row) in logs.iter_mut().zip(&moves) {
                *log -= row.iter().zip(&errors).map(|(slope, error)| slope * error).sum::<f64>();
            }
        }
        bail!("no curves agree with these quotes")
    }

    /// The curve on which payments in a currency are discounted: that of the overnight rate, or of the only rate.
    fn discount_curve(&self, instrument: &Instrument) -> CurveName {
        discount_curve(instrument, &self.layout)
    }

    /// The name of the curve that discounts payments in the currency of a rate, such as `SEK STIBOR-3M`.
    pub fn discount_name(&self, rate: &str) -> Result<CurveName> {
        Ok(self.discount_curve(&rate.parse()?))
    }

    pub fn curve_names(&self) -> impl Iterator<Item = &str> {
        self.layout.iter().map(|curve| curve.0.as_str())
    }

    /// The days that the quotes of a curve fix.
    pub fn nodes(&self, curve: &str) -> &[Date] {
        self.layout.iter().find(|(name, _)| name == curve).map_or(&[], |(_, nodes)| nodes)
    }

    pub fn curve(&self, name: &str) -> Result<&Curve<f64>> {
        if self.nodes(name).is_empty() {
            bail!("no quotes for \"{name}\", only for {}", self.curve_names().collect::<Vec<_>>().join(", "));
        }
        Ok(self.curves.get(name))
    }

    /// The quoted rate that the market gives to an instrument, in the unit of the quote.
    pub fn fair_rate(&self, name: &str) -> Result<f64> {
        let instrument: Instrument = name.parse()?;
        let start = instrument.start(self.date);
        let payments = instrument.payments(start, &self.discount_curve(&instrument));
        self.check(&instrument, &payments)?;
        Ok(self.curves.fair(&instrument, &payments, start) / instrument.unit())
    }

    /// The value of a trade and its change with every quote.
    pub fn value(&self, trade: &Trade) -> Result<Valuation> {
        let instrument: Instrument = trade.instrument.parse()?;
        let unit = instrument.unit();
        let today = instrument.start(self.date);
        let start = trade.start.unwrap_or(today);
        let mut payments = instrument.payments(start, &self.discount_curve(&instrument));
        if let (Kind::Currency(_, other), Some(agreed)) = (&instrument.kind, trade.exchange) {
            let pair = format!("{other}/{}", instrument.currency);
            let now = self
                .source
                .exchange
                .get(&pair)
                .with_context(|| format!("the market has no price for {pair}"))?;
            for payment in payments.iter_mut().filter(|payment| payment.foreign) {
                payment.known *= now / agreed;
                payment.growing.iter_mut().for_each(|growing| growing.amount *= now / agreed);
            }
        }
        payments.retain(|payment| payment.on > self.date);
        if payments.is_empty() {
            bail!("{} from {start} has ended", trade.instrument);
        }
        for payment in &mut payments {
            self.fix(&instrument, payment)?;
        }
        self.check(&instrument, &payments)?;

        let unknowns: Vec<_> =
            self.logs.iter().enumerate().map(|(i, &log)| Dual::unknown(log, i, self.logs.len())).collect();
        let curves = Curves::new(self.date, &self.layout, &unknowns, self.source.shape);
        let exchange = curves.exchange(&instrument, today);
        let (floating, one) = curves.value(&payments, &exchange);
        let fair_rate = -floating.value / one.value / unit;
        let value = (floating + one * (trade.rate * unit)) * trade.amount;
        Ok(Valuation { value: value.value, fair_rate, risk: self.risk(&value) })
    }

    /// From derivatives in the unknowns to the change with one hundredth of a percent in each quote.
    pub fn risk(&self, value: &Dual) -> Vec<f64> {
        let mut risk = vec![0.0; self.quotes.len()];
        for (slope, row) in value.slopes.iter().zip(&self.moves) {
            risk.iter_mut().zip(row).for_each(|(risk, by)| *risk += slope * by * 1e-4);
        }
        risk
    }

    /// The same curves with derivatives, for prices that are not swaps.
    pub fn with_slopes(&self) -> Curves<Dual> {
        let count = self.logs.len();
        let unknowns: Vec<_> =
            self.logs.iter().enumerate().map(|(i, &log)| Dual::unknown(log, i, count)).collect();
        Curves::new(self.date, &self.layout, &unknowns, self.source.shape)
    }

    /// The curve, if its quotes reach this day, or end at most a month before it.
    pub fn curve_until(&self, name: &str, day: Date) -> Result<&Curve<f64>> {
        let curve = self.curve(name)?;
        let last = self.nodes(name).last().context("no quotes")?;
        if days(*last, day) > 31 {
            bail!("the quotes for {name} end on {last}, and {day} is after that");
        }
        Ok(curve)
    }

    fn check(&self, instrument: &Instrument, payments: &[Payment]) -> Result<()> {
        check(instrument, payments, &self.layout)?;
        for payment in payments {
            self.curve_until(&payment.discount, payment.on)?;
            if let Some(growing) = &payment.growing {
                self.curve_until(&growing.curve, growing.to)?;
            }
        }
        Ok(())
    }

    /// Replaces the part of a floating payment that is already known by an amount.
    fn fix(&self, instrument: &Instrument, payment: &mut Payment) -> Result<()> {
        let Some(growing) = &mut payment.growing else { return Ok(()) };
        let (currency, rate) = growing.curve.split_once(' ').unwrap_or_default();
        let market = conventions(currency)?;
        let empty = BTreeMap::new();
        let fixings = self.source.fixings.get(&growing.curve).unwrap_or(&empty);
        let fixing = |day: Date| {
            fixings.get(&day).map(|rate| rate / 100.0).with_context(|| {
                format!("{instrument} needs {} of {day}, from before the day of the market", growing.curve)
            })
        };
        if let Some(term) = market.term.iter().find(|term| term.name == rate) {
            let published = add_business_days(growing.from, -market.spot, &[market.calendar]);
            if published >= self.date {
                return Ok(());
            }
            payment.known += growing.amount * fixing(published)? * term.count.years(growing.from, growing.to);
            payment.growing = None;
            return Ok(());
        }
        if growing.from >= self.date {
            return Ok(());
        }
        let until = self.date.min(growing.to);
        let growth = compound(market, growing.from, until, fixing)?;
        payment.known += growing.amount * (growth - 1.0);
        growing.amount *= growth;
        growing.from = until;
        Ok(())
    }
}

/// How one unit grows with the overnight rate of each business day. A rate counts until the next business day.
fn compound(
    market: &crate::conventions::Conventions,
    from: Date,
    to: Date,
    fixing: impl Fn(Date) -> Result<f64>,
) -> Result<f64> {
    let (mut growth, mut day) = (1.0, from);
    while day < to {
        let next = add_business_days(day, 1, &[market.calendar]).min(to);
        growth *= 1.0 + fixing(day)? * market.overnight.count.years(day, next);
        day = next;
    }
    Ok(growth)
}

/// The average of published overnight rates over a period, compounded as the central banks do. In percent.
pub fn average(currency: &str, fixings: &BTreeMap<Date, f64>, from: Date, to: Date) -> Result<f64> {
    let market = conventions(currency)?;
    if from >= to {
        bail!("the period from {from} to {to} has no days");
    }
    let name = &market.overnight.name;
    let growth = compound(market, from, to, |day| {
        fixings.get(&day).map(|rate| rate / 100.0).with_context(|| format!("no {name} of {day}"))
    })?;
    Ok((growth - 1.0) / market.overnight.count.years(from, to) * 100.0)
}

fn years(from: Date, to: Date) -> f64 {
    f64::from(days(from, to)) / 365.0
}

fn discount_curve(instrument: &Instrument, layout: &[(CurveName, Vec<Date>)]) -> CurveName {
    let overnight = format!("{} {}", instrument.currency, instrument.conventions().overnight.name);
    if layout.iter().any(|(name, _)| *name == overnight) { overnight } else { instrument.curve() }
}

fn check(instrument: &Instrument, payments: &[Payment], layout: &[(CurveName, Vec<Date>)]) -> Result<()> {
    let growing = payments.iter().filter_map(|payment| payment.growing.as_ref());
    let needed =
        payments.iter().map(|payment| &payment.discount).chain(growing.map(|growing| &growing.curve));
    for curve in needed {
        if !layout.iter().any(|(name, _)| name == curve) {
            bail!("{instrument} needs quotes for {curve}");
        }
    }
    Ok(())
}

/// Decides which curve each quote fixes, and until which day.
fn arrange(source: &Quotes) -> Result<(Vec<Quote>, Layout)> {
    let mut parsed = Vec::new();
    for (name, &quote) in &source.quotes {
        let instrument: Instrument = name.parse()?;
        let rate = quote * instrument.unit();
        if !(-0.5..=1.0).contains(&rate) {
            bail!("{name} = {quote} is neither a percentage nor, for a basis swap, hundredths of one");
        }
        parsed.push((instrument, rate));
    }
    let fixes = |instrument: &Instrument| match &instrument.kind {
        // Next to a swap of the same length, the only new thing in a basis swap is the overnight rate.
        Kind::Basis(tenor) => {
            let swap = Instrument { kind: Kind::Swap(*tenor), ..instrument.clone() };
            if parsed.iter().any(|(other, _)| *other == swap) {
                format!("{} {}", instrument.currency, instrument.conventions().overnight.name)
            } else {
                instrument.curve()
            }
        }
        _ => instrument.curve(),
    };
    // The names are enough to know the curves. The payments need to know them, to choose how to discount.
    let mut layout: Layout = Vec::new();
    for (instrument, _) in &parsed {
        let curve = fixes(instrument);
        if !layout.iter().any(|(name, _)| *name == curve) {
            layout.push((curve, Vec::new()));
        }
    }
    layout.sort();
    let mut quotes = Vec::new();
    for (instrument, rate) in &parsed {
        let payments =
            instrument.payments(instrument.start(source.date), &discount_curve(instrument, &layout));
        check(instrument, &payments, &layout)?;
        let until = payments.iter().map(|payment| payment.on).max().context("no payments")?;
        if until <= source.date {
            bail!("{instrument} ended before {}", source.date);
        }
        quotes.push(Quote {
            curve: fixes(instrument),
            instrument: instrument.clone(),
            rate: *rate,
            payments,
            until,
        });
    }
    quotes.sort_by(|a, b| (&a.curve, a.until).cmp(&(&b.curve, b.until)));
    if let Some([a, b]) = quotes.array_windows().find(|[a, b]| a.curve == b.curve && a.until == b.until) {
        bail!("{} and {} both end on {}, keep one", a.instrument, b.instrument, a.until);
    }
    for (name, nodes) in &mut layout {
        *nodes = quotes.iter().filter(|quote| quote.curve == *name).map(|quote| quote.until).collect();
    }
    Ok((quotes, layout))
}

/// The inverse of a square matrix, by elimination. Empty rows stand for zeros.
fn invert(mut rows: Vec<Vec<f64>>) -> Result<Vec<Vec<f64>>> {
    let n = rows.len();
    for (i, row) in rows.iter_mut().enumerate() {
        row.resize(2 * n, 0.0);
        row[n + i] = 1.0;
    }
    for column in 0..n {
        let pivot = (column..n)
            .max_by(|&a, &b| rows[a][column].abs().total_cmp(&rows[b][column].abs()))
            .context("no quotes")?;
        rows.swap(column, pivot);
        let pivot_row = std::mem::take(&mut rows[column]);
        if pivot_row[column].abs() < 1e-12 || !pivot_row[column].is_finite() {
            bail!("a part of a curve has no quote of its own");
        }
        for row in rows.iter_mut().filter(|row| !row.is_empty()) {
            let factor = row[column] / pivot_row[column];
            if factor != 0.0 {
                row.iter_mut().zip(&pivot_row).skip(column).for_each(|(value, by)| *value -= factor * by);
            }
        }
        rows[column] = pivot_row;
    }
    for (i, row) in rows.iter_mut().enumerate() {
        let pivot = row[i];
        *row = row[n..].iter().map(|value| value / pivot).collect();
    }
    Ok(rows)
}
