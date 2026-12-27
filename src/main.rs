use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use jiff::civil::Date;
use nordrates::{
    BOOK, MARKET,
    book::{Book, Report},
    history::Leaving,
    market::Market,
    mortgage::{Mortgage, NEW_RULE},
};
use std::{fs, path::PathBuf, process::ExitCode};

/// Curves, swaps, bonds and mortgages of the Nordic interest rate markets.
#[derive(Parser)]
#[command(version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print an example file, to save and change
    Example { file: File },
    /// Build the curves of a market and print them
    Curves {
        market: PathBuf,
        /// Print everything as JSON
        #[arg(long)]
        json: bool,
    },
    /// Value a book, with what moves it and what would hedge it
    Price {
        market: PathBuf,
        book: PathBuf,
        /// Print everything as JSON
        #[arg(long)]
        json: bool,
    },
    /// Estimate what a bank may ask from someone who leaves a Swedish mortgage early
    Mortgage(Leave),
}

#[derive(Clone, ValueEnum)]
enum File {
    Market,
    Book,
}

#[derive(Args)]
struct Leave {
    /// What is left of the loan, in kronor
    #[arg(long)]
    amount: f64,
    /// The rate of the loan, in percent
    #[arg(long)]
    rate: f64,
    /// The day on which the rate was fixed
    #[arg(long)]
    from: Date,
    /// The day until which it is fixed
    #[arg(long)]
    until: Date,
    /// The day on which the loan is paid back
    #[arg(long)]
    leave: Date,
    /// How much is paid off each year, in kronor
    #[arg(long, default_value_t = 0.0)]
    amortisation: f64,
    /// For a day after the last published rates: by how many points rates change until then
    #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
    change: f64,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    match Arguments::parse().command {
        Command::Example { file: File::Market } => print!("{MARKET}"),
        Command::Example { file: File::Book } => print!("{BOOK}"),
        Command::Curves { market, json } => {
            let market = read(&market, Market::read)?;
            let views =
                market.curve_names().map(|name| market.view(name, 6, 30)).collect::<Result<Vec<_>>>()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&views)?);
                return Ok(());
            }
            for view in views {
                println!("{:<16}{:>12}{:>10}{:>10}", view.name, "Discount", "Zero", "Forward");
                for point in view.points {
                    println!(
                        "{:<16}{:>12.6}{:>9.3}%{:>9.3}%",
                        point.date.to_string(),
                        point.discount,
                        point.zero,
                        point.forward
                    );
                }
                println!();
            }
        }
        Command::Price { market, book, json } => {
            let market = read(&market, Market::read)?;
            let report = read(&book, |text| Book::read(text)?.report(&market))?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print(&market, &report);
            }
        }
        Command::Mortgage(leave) => {
            let Leave { amount, rate, from, until, leave, amortisation, change } = leave;
            let mortgage =
                Mortgage { amount, rate, amortisation, every: 1, fixed_until: until, repaid: leave };
            let left = Leaving { mortgage, fixed_from: from, change }.estimate()?;
            let rates = left.rates;
            let (old, new) = (left.compensation.old, left.compensation.new);
            println!("The bank may ask for about {} kronor.\n", kronor(left.allowed));
            let applies = |rule: bool| if rule { "  applies to this loan" } else { "" };
            println!("Rates fixed until 2025-06-30{:>12}{}", kronor(old), applies(from < NEW_RULE));
            println!("Rates fixed since 2025-07-01{:>12}{}", kronor(new), applies(from >= NEW_RULE));
            println!("\nSwap rate at the end of {:.7}{:>12.2}%", left.then.to_string(), rates.swap_then);
            println!("Swap rate at the end of {:.7}{:>12.2}%", left.now.to_string(), rates.swap_now);
            println!("Covered bonds then, plus one point{:>9.2}%", rates.covered_now + 1.0);
        }
    }
    Ok(())
}

fn read<T>(path: &PathBuf, parse: impl FnOnce(&str) -> Result<T>) -> Result<T> {
    let text = fs::read_to_string(path).with_context(|| format!("can't read {}", path.display()))?;
    parse(&text).with_context(|| path.display().to_string())
}

fn print(market: &Market, report: &Report) {
    println!("{} \n", market.date);
    println!("{:<28}{:>16}{:>16}{:>10}{:>12}", "", "Amount", "Value", "Rate", "Asset swap");
    for position in &report.positions {
        let rate = position.fair_rate.or(position.price.map(|price| price.percent));
        println!(
            "{:<28}{:>16}{:>16}{:>10}{:>12}",
            position.name,
            kronor(position.amount),
            kronor(position.value),
            rate.map_or("".into(), |rate| format!("{rate:.3}%")),
            position.spreads.map_or("".into(), |spreads| format!("{:.1}", spreads.asset_swap)),
        );
    }
    println!("{:<44}{:>16}\n", "Together", kronor(report.value));
    println!("{:<28}{:>16}{:>16}", "When this quote rises 0.01%", "Gain", "Hedge");
    for ((quote, risk), hedge) in market.quotes.iter().zip(&report.risk).zip(&report.hedge) {
        println!("{:<28}{:>16}{:>16}", quote.instrument.to_string(), kronor(*risk), kronor(*hedge));
    }
}

fn kronor(value: f64) -> String {
    let digits = value.abs().round().to_string();
    let groups: Vec<_> =
        digits.as_bytes().rchunks(3).rev().map(|group| String::from_utf8_lossy(group)).collect();
    format!("{}{}", if value <= -0.5 { "-" } else { "" }, groups.join(","))
}
