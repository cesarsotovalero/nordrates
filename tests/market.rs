use jiff::civil::date;
use nordrates::bond::{Bond, Floater};
use nordrates::book::Book;
use nordrates::market::{Market, Trade};

const MADE_UP: &str = include_str!("../examples/made-up.toml");

fn trade(instrument: &str, rate: f64, amount: f64) -> Trade {
    Trade { instrument: instrument.into(), rate, amount, start: None, exchange: None }
}

#[test]
fn quotes_come_back() {
    for shape in ["smooth", "steps"] {
        let market = Market::read(&MADE_UP.replace("smooth", shape)).unwrap();
        assert_eq!(market.quotes.len(), 21);
        for quote in &market.quotes {
            let rate = market.fair_rate(&quote.instrument.to_string()).unwrap() * quote.instrument.unit();
            assert!((rate - quote.rate).abs() < 1e-12, "{} is {rate}", quote.instrument);
        }
    }
}

#[test]
fn a_hedge_leaves_no_risk() {
    let market = Market::read(MADE_UP).unwrap();
    let book = "[[trade]]\ninstrument = \"SEK STIBOR-3M 7Y\"\nrate = 2.5\namount = 1e8\n
        [[bond]]\nname = \"bond\"\ncoupon = 3\nmaturity = \"2031-04-16\"\nyield = 3.1\namount = 5e8";
    let report = Book::read(book).unwrap().report(&market).unwrap();
    let mut left = report.risk.clone();
    for (quote, amount) in market.quotes.iter().zip(&report.hedge) {
        let hedge = trade(&quote.instrument.to_string(), quote.rate / quote.instrument.unit(), *amount);
        let hedge = market.value(&hedge).unwrap();
        assert!(hedge.value.abs() < 1e-3, "{} at its quote is worth {}", quote.instrument, hedge.value);
        left.iter_mut().zip(hedge.risk).for_each(|(left, risk)| *left += risk);
    }
    assert!(report.risk.iter().any(|risk| risk.abs() > 1e4));
    assert!(left.iter().all(|risk| risk.abs() < 1e-3), "{left:?}");
}

/// On the day of a payment, a floater that pays the spread that the market asks for is worth its amount.
#[test]
fn a_floater_at_its_spread_is_worth_its_amount() {
    let market = Market::read(MADE_UP).unwrap();
    let curve = market.curve("SEK STIBOR-3M").unwrap();
    // 28 March 2027 is a Sunday, and the Monday after it is that of Easter.
    let (settlement, next) = (date(2026, 12, 28), date(2027, 3, 30));
    let forward = curve.discount(settlement) / curve.discount(next) - 1.0;
    let coupon = forward * 360.0 / 92.0 * 100.0 + 0.45;
    let floater = Floater { name: "floater".into(), margin: 45.0, maturity: date(2029, 12, 28), coupon };
    let (price, _) = floater.price(settlement, curve, 45.0).unwrap();
    assert!((price - 100.0).abs() < 1e-9, "{price}");
    assert!(floater.price(settlement, curve, 60.0).unwrap().0 < 99.7);
}

#[test]
fn a_yield_comes_back_from_its_price() {
    let bond = Bond { name: "bond".into(), coupon: 0.125, maturity: date(2031, 5, 12) };
    let settlement = date(2026, 12, 2);
    for percent in [-1.0, 0.0, 2.8, 15.0] {
        let price = bond.from_yield(settlement, percent).unwrap();
        assert!((bond.from_clean(settlement, price.clean).unwrap().percent - percent).abs() < 1e-9);
    }
}

#[test]
fn mistakes_are_named() {
    let changed = [
        ("STIBOR-3M 5Y\" = 2.64", "STIBOR-3M 5Y\" = 264", "264 is neither a percentage nor"),
        ("STIBOR-3M 5Y", "STIBOR-6M 5Y", "the rates in SEK are SWESTR and STIBOR-3M"),
        ("SWESTR 5Y", "SWESTR 24M", "keep one"),
        ("SWESTR 5Y", "SWESTR 5X", "\"5X\" is not a term such as 1W, 3M, 10Y or 2031-12-01"),
        ("2026-12-23", "1826-12-23", "out of range"),
        ("smooth", "wavy", "expected `steps` or `smooth`"),
    ];
    for (from, to, expected) in changed {
        assert!(MADE_UP.contains(from), "{from}");
        let error = format!("{:#}", Market::read(&MADE_UP.replace(from, to)).err().expect(to));
        assert!(error.contains(expected), "{error}");
    }
    let market = Market::read(MADE_UP).unwrap();
    let trades = [
        ("NOK NIBOR-3M 5Y", "needs quotes for NOK NIBOR-3M"),
        ("SEK", "expected a currency, a rate and a term"),
        ("SEK STIBOR-3M 50Y", "the quotes for SEK SWESTR end on 2036-12-30"),
    ];
    for (instrument, expected) in trades {
        let error = format!("{:#}", market.value(&trade(instrument, 2.0, 1e6)).unwrap_err());
        assert!(error.contains(expected), "{error}");
    }
}
