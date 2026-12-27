//! What the web page calls. Everything travels as JSON.

use crate::{
    book::Book,
    history::{self, Leaving},
    market::{Market, Quotes},
    view::CurveView,
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct Question {
    market: Quotes,
    book: Book,
}

#[derive(Serialize)]
struct Answer {
    quotes: Vec<Quote>,
    curves: Vec<CurveView>,
    report: crate::book::Report,
}

#[derive(Serialize)]
struct Quote {
    name: String,
    curve: String,
}

fn error(error: anyhow::Error) -> JsError {
    JsError::new(&format!("{error:#}"))
}

fn write(value: Result<impl Serialize>) -> Result<String, JsError> {
    Ok(serde_json::to_string(&value.map_err(error)?)?)
}

/// The market and the book of the example, as one question to change and ask.
#[wasm_bindgen]
pub fn example() -> Result<String, JsError> {
    let question = || -> Result<_> {
        let market: Quotes = toml::from_str(crate::MARKET)?;
        Ok(serde_json::json!({ "market": market, "book": Book::read(crate::BOOK)? }))
    };
    write(question())
}

/// Curves, prices, risk and hedges.
#[wasm_bindgen]
pub fn report(question: &str) -> Result<String, JsError> {
    let answer = || -> Result<_> {
        let Question { market, book } = serde_json::from_str(question)?;
        let market = Market::new(market)?;
        Ok(Answer {
            quotes: market
                .quotes
                .iter()
                .map(|quote| Quote { name: quote.instrument.to_string(), curve: quote.curve.clone() })
                .collect(),
            curves: market.curve_names().map(|name| market.view(name, 1, 12)).collect::<Result<_>>()?,
            report: book.report(&market)?,
        })
    };
    write(answer())
}

/// The rates of every month.
#[wasm_bindgen]
pub fn months() -> Result<String, JsError> {
    write(Ok(history::months()))
}

/// What it costs to leave a mortgage on its day, and at the end of each month of its fixed rate.
#[wasm_bindgen]
pub fn leave(leaving: &str) -> Result<String, JsError> {
    let answer = || -> Result<_> {
        let leaving: Leaving = serde_json::from_str(leaving)?;
        Ok(serde_json::json!({ "left": leaving.estimate()?, "months": leaving.each_month()? }))
    };
    write(answer())
}
