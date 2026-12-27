use jiff::{ToSpan, civil::date};
use nordrates::MARKET;
use nordrates::history::{Leaving, months};
use nordrates::market::Quotes;
use nordrates::mortgage::{Mortgage, Rates};

fn mortgage() -> Mortgage {
    Mortgage {
        amount: 3e6,
        rate: 3.91,
        amortisation: 0.0,
        every: 1,
        fixed_until: date(2028, 10, 31),
        repaid: date(2026, 11, 30),
    }
}

#[test]
fn the_data_has_every_month() {
    let months = months();
    for pair in months.windows(2) {
        assert_eq!(pair[1].date, pair[0].date.first_of_month().saturating_add(1.month()).last_of_month());
    }
    for month in months {
        assert!(month.swaps.iter().map(|swap| swap.0).eq((1..=10).map(f64::from)), "{}", month.date);
        assert_eq!(month.covered.len(), 2, "{}", month.date);
        assert!(month.swaps.iter().chain(&month.covered).all(|rate| (-2.0..8.0).contains(&rate.1)));
    }
}

#[test]
fn the_example_market_is_the_last_month() {
    let market: Quotes = toml::from_str(MARKET).unwrap();
    let last = months().last().unwrap();
    assert_eq!(market.date, last.date);
    for (years, rate) in last.swaps.iter().filter(|swap| [2.0, 3.0, 5.0, 10.0].contains(&swap.0)) {
        assert_eq!(market.quotes[&format!("SEK STIBOR-3M {years}Y")], *rate);
    }
}

/// Without payments on the loan, the new rule is an annuity, which has a formula of its own.
#[test]
fn the_new_rule_is_an_annuity() {
    let mortgage = Mortgage { repaid: date(2026, 10, 15), fixed_until: date(2028, 10, 15), ..mortgage() };
    let rates = Rates { swap_then: 3.5, swap_now: 2.8, covered_now: 3.0 };
    let (then, now) = (1.035f64.powf(1.0 / 12.0) - 1.0, 1.028f64.powf(1.0 / 12.0) - 1.0);
    let expected = 3e6 * (then - now) * (1.0 - (1.0 + now).powi(-24)) / now;
    let new = mortgage.compensation(&rates).unwrap().new;
    assert!((new - expected).abs() < 1e-6, "{new} and not {expected}");
}

/// Both rules give nothing back to a customer who leaves after rates rose.
#[test]
fn compensation_is_never_negative() {
    let rates = Rates { swap_then: 1.0, swap_now: 5.0, covered_now: 5.0 };
    let compensation = mortgage().compensation(&rates).unwrap();
    assert_eq!((compensation.old, compensation.new), (0.0, 0.0));
}

#[test]
fn the_day_of_fixing_decides_the_rule() {
    let leave = |fixed_from| {
        let mortgage = Mortgage { rate: 5.0, fixed_until: date(2030, 6, 30), ..mortgage() };
        Leaving { mortgage, fixed_from, change: 0.0 }.estimate().unwrap()
    };
    let (before, after) = (leave(date(2025, 6, 30)), leave(date(2025, 7, 1)));
    assert_eq!(before.allowed, before.compensation.old);
    assert_eq!(after.allowed, after.compensation.new);
    assert_ne!(before.compensation.old, before.compensation.new);
}

#[test]
fn a_loan_that_is_paid_off_was_larger_before() {
    let mut mortgage = mortgage();
    mortgage.amortisation = 60_000.0;
    let leaving = Leaving { mortgage, fixed_from: date(2023, 10, 31), change: -1.0 };
    let months = leaving.each_month().unwrap();
    assert_eq!(months.len(), 60);
    let same = months.iter().find(|left| left.repaid == leaving.mortgage.repaid).unwrap();
    assert_eq!(same.allowed, leaving.estimate().unwrap().allowed);
    let mut smaller = leaving.clone();
    smaller.mortgage.amortisation = 0.0;
    assert!(smaller.each_month().unwrap()[10].compensation.new < months[10].compensation.new);
}
