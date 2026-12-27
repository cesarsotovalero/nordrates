//! Examples that Swedish authorities calculated and published.

use jiff::civil::date;
use nordrates::{
    bond::Bond,
    mortgage::{Mortgage, Rates},
};

/// https://www.riksgalden.se/globalassets/dokument_eng/debt/calculation/nominal-bonds-2023.pdf
/// The clean price is rounded to three decimals, and the amount to pay follows from the rounded price.
#[test]
fn price_of_a_government_bond() {
    let bond = Bond { name: "SGB 1053".into(), coupon: 3.5, maturity: date(2039, 3, 30) };
    let settlement = Bond::settlement(date(2023, 3, 13));
    assert_eq!(settlement, date(2023, 3, 15));
    let price = bond.from_yield(settlement, 2.261).unwrap();
    assert_eq!(format!("{:.6}", price.accrued), "3.354167");
    assert_eq!(format!("{:.3}", price.clean), "116.514");
    assert_eq!(price.pays(100e6), 119_868_167.0);
}

/// Table 1 in the memo of Finansinspektionen of 17 June 2025 (dnr 24-16083), page 28: one million kronor, 24 months
/// left, 20,000 kronor paid off each year, compared with 3.548%. The memo doesn't say how often interest is paid.
/// With one payment a year, every number is less than 1% away.
#[test]
fn compensation_under_the_old_rule() {
    let table = [(5.5, 36_420.0), (5.25, 31_761.0), (5.0, 27_102.0), (4.75, 22_443.0), (4.5, 17_784.0)];
    for (rate, published) in table {
        let mortgage = Mortgage {
            amount: 1e6,
            rate,
            amortisation: 20_000.0,
            every: 12,
            fixed_until: date(2027, 6, 17),
            repaid: date(2025, 6, 17),
        };
        let rates = Rates { swap_then: 0.0, swap_now: 0.0, covered_now: 2.548 };
        let old = mortgage.compensation(&rates).unwrap().old;
        assert!((old / published - 1.0).abs() < 0.01, "{rate}%: {old:.0} and not {published}");
    }
}
