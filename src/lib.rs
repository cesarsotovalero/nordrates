//! Curves, swaps, bonds and mortgages of the Nordic interest rate markets. Start with [`market::Market`].

pub mod bond;
pub mod book;
pub mod calendar;
pub mod conventions;
pub mod curve;
pub mod history;
pub mod instrument;
pub mod market;
pub mod mortgage;
pub mod real;
pub mod view;
#[cfg(target_arch = "wasm32")]
mod wasm;

/// The example market and the example book.
pub const MARKET: &str = include_str!("../examples/sweden.toml");
pub const BOOK: &str = include_str!("../examples/book.toml");
