//! A list of positions in one file, valued together: what they are worth, what moves them, and what would hedge them.

use crate::{
    bond::{Bond, Floater, Price, Spreads},
    market::{Market, Trade},
    real::Real,
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Book {
    pub trade: Vec<Trade>,
    pub bond: Vec<BondPosition>,
    pub floater: Vec<FloaterPosition>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BondPosition {
    #[serde(flatten)]
    pub bond: Bond,
    pub amount: f64,
    /// In percent, as the market quotes it.
    #[serde(rename = "yield")]
    pub percent: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FloaterPosition {
    #[serde(flatten)]
    pub floater: Floater,
    pub amount: f64,
    /// Over STIBOR, in hundredths of a percent, as the market quotes it.
    pub spread: f64,
}

#[derive(Debug, Serialize)]
pub struct Position {
    pub name: String,
    pub amount: f64,
    pub value: f64,
    /// The change in value when a quote rises by a hundredth of a percent, for each quote of the market.
    pub risk: Vec<f64>,
    /// For swaps, the rate at which it would be worth nothing.
    pub fair_rate: Option<f64>,
    pub price: Option<Price>,
    pub spreads: Option<Spreads>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub positions: Vec<Position>,
    pub value: f64,
    pub risk: Vec<f64>,
    /// For each quote, the amount of that instrument, traded today at its quote, that takes its risk away.
    /// Positive to receive the rate.
    pub hedge: Vec<f64>,
}

impl Book {
    pub fn read(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }

    pub fn report(&self, market: &Market) -> Result<Report> {
        let mut positions = Vec::new();
        for trade in &self.trade {
            let valued = market.value(trade).with_context(|| trade.instrument.clone())?;
            positions.push(Position {
                name: trade.instrument.clone(),
                amount: trade.amount,
                value: valued.value,
                risk: valued.risk,
                fair_rate: Some(valued.fair_rate),
                price: None,
                spreads: None,
            });
        }
        let slopes = market.with_slopes();
        let settlement = Bond::settlement(market.date);
        for BondPosition { bond, amount, percent } in &self.bond {
            let position = || -> Result<Position> {
                let price = bond.from_yield(settlement, *percent)?;
                let spreads = bond.spreads(market, &price)?;
                // The spread to the curve stays, so the bond moves with the swap market.
                let curve = slopes.get(&market.discount_name("SEK STIBOR-3M")?);
                let moving = bond.on_curve(settlement, curve, spreads.curve / 1e4)? * (amount / 100.0);
                Ok(Position {
                    name: bond.name.clone(),
                    amount: *amount,
                    value: price.dirty * amount / 100.0,
                    risk: market.risk(&moving),
                    fair_rate: None,
                    price: Some(price),
                    spreads: Some(spreads),
                })
            };
            positions.push(position().with_context(|| bond.name.clone())?);
        }
        for FloaterPosition { floater, amount, spread } in &self.floater {
            let position = || -> Result<Position> {
                market.curve_until("SEK STIBOR-3M", floater.maturity)?;
                let (price, _) = floater.price(settlement, slopes.get("SEK STIBOR-3M"), *spread)?;
                let value = price * (amount / 100.0);
                Ok(Position {
                    name: floater.name.clone(),
                    amount: *amount,
                    value: value.value(),
                    risk: market.risk(&value),
                    fair_rate: None,
                    price: None,
                    spreads: None,
                })
            };
            positions.push(position().with_context(|| floater.name.clone())?);
        }
        let mut risk = vec![0.0; market.quotes.len()];
        for position in &positions {
            risk.iter_mut().zip(&position.risk).for_each(|(sum, risk)| *sum += risk);
        }
        // A new contract at its quote only moves with that quote.
        let hedge = risk.iter().enumerate().map(|(i, risk)| {
            let instrument = market.quotes[i].instrument.to_string();
            let rate = market.quotes[i].rate / market.quotes[i].instrument.unit();
            let one = market.value(&Trade { instrument, rate, amount: 1.0, start: None, exchange: None })?;
            Ok(-risk / one.risk[i])
        });
        Ok(Report {
            value: positions.iter().map(|position| position.value).sum(),
            hedge: hedge.collect::<Result<_>>()?,
            risk,
            positions,
        })
    }
}
