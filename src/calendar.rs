//! Business days, day counts and payment schedules.

use anyhow::{Context, Result, bail};
use jiff::{
    Span, ToSpan,
    civil::{Date, Weekday, date},
};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// Days on which banks are closed, besides Saturdays and Sundays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Calendar {
    Sweden,
    Norway,
    Denmark,
    /// Days on which the euro payment system is closed.
    Euro,
}

impl Calendar {
    fn is_holiday(self, day: Date) -> bool {
        let (month, number, year) = (day.month(), day.day(), day.year());
        let since_easter = (day - easter(year)).get_days();
        let friday_or_monday = matches!(since_easter, -2 | 1);
        match self {
            Self::Sweden => {
                friday_or_monday
                    || since_easter == 39
                    || (since_easter == 50 && year < 2005)
                    || matches!((month, number), (1, 1 | 6) | (5, 1) | (12, 24..=26 | 31))
                    || ((month, number) == (6, 6) && year >= 2005)
                    || (month == 6 && (19..=25).contains(&number) && day.weekday() == Weekday::Friday)
            }
            Self::Norway => {
                friday_or_monday
                    || matches!(since_easter, -3 | 39 | 50)
                    || matches!((month, number), (1, 1) | (5, 1 | 17) | (12, 25 | 26))
                    || ((month, number) == (12, 24) && year >= 2002)
            }
            Self::Denmark => {
                friday_or_monday
                    || matches!(since_easter, -3 | 39 | 50)
                    || (since_easter == 26 && year < 2024)
                    || (since_easter == 40 && year >= 2009)
                    || matches!((month, number), (1, 1) | (6, 5) | (12, 24..=26 | 31))
            }
            Self::Euro => friday_or_monday || matches!((month, number), (1, 1) | (5, 1) | (12, 25 | 26)),
        }
    }
}

/// Easter Sunday, by the method of Meeus, Jones and Butcher.
fn easter(year: i16) -> Date {
    let y = i32::from(year);
    let (a, b, c) = (y % 19, y / 100, y % 100);
    let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    date(year, (n / 31) as i8, (n % 31 + 1) as i8)
}

/// A business day is one in all of the calendars.
pub fn is_business_day(day: Date, calendars: &[Calendar]) -> bool {
    !matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday)
        && !calendars.iter().any(|calendar| calendar.is_holiday(day))
}

/// The day itself if it is a business day, or else the closest one in the direction of `step`.
fn move_to_business_day(mut day: Date, step: Span, calendars: &[Calendar]) -> Date {
    while !is_business_day(day, calendars) {
        day += step;
    }
    day
}

/// The day that is some business days later, or earlier. For zero, the day itself or the next business day.
pub fn add_business_days(day: Date, count: i32, calendars: &[Calendar]) -> Date {
    let step = if count < 0 { -1.day() } else { 1.day() };
    let mut day = move_to_business_day(day, step, calendars);
    for _ in 0..count.abs() {
        day = move_to_business_day(day + step, step, calendars);
    }
    day
}

/// The next business day, or the one before if that is in another month ("modified following").
pub fn adjust(day: Date, calendars: &[Calendar]) -> Date {
    let next = move_to_business_day(day, 1.day(), calendars);
    if next.month() == day.month() { next } else { move_to_business_day(day, -1.day(), calendars) }
}

/// How a period becomes a part of a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum DayCount {
    #[serde(rename = "ACT/360")]
    Actual360,
    #[serde(rename = "ACT/365")]
    Actual365,
    /// Every month has 30 days, and so has the 31st of both dates.
    #[serde(rename = "30E/360")]
    Thirty360,
}

impl DayCount {
    pub fn years(self, from: Date, to: Date) -> f64 {
        match self {
            Self::Actual360 => f64::from(days(from, to)) / 360.0,
            Self::Actual365 => f64::from(days(from, to)) / 365.0,
            Self::Thirty360 => f64::from(days_30e(from, to)) / 360.0,
        }
    }
}

pub fn days(from: Date, to: Date) -> i32 {
    (to - from).get_days()
}

pub fn days_30e(from: Date, to: Date) -> i32 {
    let day = |date: Date| i32::from(date.day()).min(30);
    (i32::from(to.year()) - i32::from(from.year())) * 360
        + (i32::from(to.month()) - i32::from(from.month())) * 30
        + day(to)
        - day(from)
}

/// How long a contract lasts, as the market writes it: `1W`, `3M`, `10Y`, or until a day such as `2031-12-01`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tenor {
    Days(i32),
    Months(i32),
    Until(Date),
}

impl FromStr for Tenor {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        if let Ok(day) = text.parse() {
            return Ok(Self::Until(day));
        }
        let wrong = || format!("\"{text}\" is not a term such as 1W, 3M, 10Y or 2031-12-01");
        let (count, unit) = text.split_at_checked(text.len().saturating_sub(1)).with_context(wrong)?;
        let count: i32 = count.parse().with_context(wrong)?;
        if !(1..=1200).contains(&count) {
            bail!(wrong());
        }
        Ok(match unit {
            "D" => Self::Days(count),
            "W" => Self::Days(count * 7),
            "M" => Self::Months(count),
            "Y" if count <= 100 => Self::Months(count * 12),
            _ => bail!(wrong()),
        })
    }
}

impl Tenor {
    pub fn after(self, day: Date) -> Date {
        match self {
            Self::Days(count) => day + count.days(),
            Self::Months(count) => day + count.months(),
            Self::Until(end) => end,
        }
    }
}

/// The dates between `start` and `end`, every so many months counted back from the end. The first period can be
/// shorter. With calendars, each date moves to a business day.
pub fn schedule(start: Date, end: Date, months: i32, calendars: &[Calendar]) -> Vec<Date> {
    let mut dates = vec![end];
    for count in 1.. {
        let day = end - Span::new().months(count * months);
        if day <= start {
            break;
        }
        dates.push(day);
    }
    dates.push(start);
    dates.reverse();
    let mut dates: Vec<_> = dates.into_iter().map(|day| adjust(day, calendars)).collect();
    dates.dedup();
    dates
}

/// The third Wednesday of a month, on which standard contracts start.
pub fn third_wednesday(year: i16, month: i8) -> Date {
    let first = date(year, month, 1);
    let until = (i32::from(Weekday::Wednesday.to_monday_zero_offset())
        - i32::from(first.weekday().to_monday_zero_offset()))
    .rem_euclid(7);
    first + (until + 14).days()
}
