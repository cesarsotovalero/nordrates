//! The averages and the index that the Riksbank published, calculated again from the rate of each day.

use jiff::{ToSpan, civil::Date};
use nordrates::calendar::{Calendar, is_business_day};
use nordrates::market::average;
use std::collections::BTreeMap;

/// The Riksbank counts a period back from the day of publication, to the business day before it, unless that is in
/// another month. A week always goes to the business day before.
fn start(end: Date, months: i32) -> Date {
    let open = |day: &Date| is_business_day(*day, &[Calendar::Sweden]);
    let start = if months == 0 { end - 7.days() } else { end - months.months() };
    let before = (0i32..).map(|days| start - days.days()).find(open).unwrap();
    if months == 0 || before.month() == start.month() {
        before
    } else {
        (0i32..).map(|days| start + days.days()).find(open).unwrap()
    }
}

#[test]
fn published_averages_come_out() {
    let text = include_str!("swestr.csv");
    let rows: Vec<Vec<_>> = text.lines().skip(3).map(|line| line.split(',').collect()).collect();
    let number = |cell: &str| cell.parse::<f64>().ok();
    let day = |row: &Vec<&str>| row[0].parse::<Date>().unwrap();
    let rates: BTreeMap<_, _> = rows.iter().filter_map(|row| Some((day(row), number(row[1])?))).collect();
    let (mut compared, mut wrong) = (0, Vec::new());
    for row in &rows {
        let end = day(row);
        for (column, months) in [(2, 0), (3, 1), (4, 2), (5, 3), (6, 6)] {
            if let Some(published) = number(row[column]) {
                let own = average("SEK", &rates, start(end, months), end).unwrap();
                compared += 1;
                if (own - published).abs() > 0.500001e-5 {
                    wrong.push((end, months, own, published));
                }
            }
        }
        let first = *rates.keys().next().unwrap();
        if end > first {
            let own = average("SEK", &rates, first, end).unwrap() / 100.0;
            let index = 100.0 * (1.0 + own * f64::from((end - first).get_days()) / 360.0);
            assert!((index - number(row[7]).unwrap()).abs() < 1e-8, "{end}: {index}");
        }
    }
    assert!(wrong.is_empty(), "{} of {compared}: {:?}", wrong.len(), &wrong[..wrong.len().min(20)]);
    assert_eq!(compared, 6429);
}
