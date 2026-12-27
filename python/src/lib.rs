//! The engine for Python. Files are texts, and positions, prices and reports are dictionaries.

use anyhow::Result;
use engine::{bond, book, calendar, instrument, market, mortgage};
use jiff::civil::Date;
use pyo3::{
    prelude::*,
    types::{PyAny, PyDict},
};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;

fn json<'py>(py: Python<'py>) -> PyResult<Bound<'py, PyModule>> {
    py.import("json")
}

/// A dictionary as a type of the engine. Days can be `datetime.date` or text.
fn read<T: DeserializeOwned>(value: &Bound<PyAny>) -> Result<T> {
    let py = value.py();
    let options = PyDict::new(py);
    options.set_item("default", py.get_type::<pyo3::types::PyString>())?;
    let text: String = json(py)?.call_method("dumps", (value,), Some(&options))?.extract()?;
    Ok(serde_json::from_str(&text)?)
}

fn write<'py>(py: Python<'py>, value: &impl Serialize) -> Result<Bound<'py, PyAny>> {
    Ok(json(py)?.call_method1("loads", (serde_json::to_string(value)?,))?)
}

fn day(value: &Bound<PyAny>) -> Result<Date> {
    Ok(value.str()?.to_str()?.parse()?)
}

/// The curves that agree with all quotes of a day.
#[pyclass(frozen)]
struct Market(market::Market);

#[pymethods]
impl Market {
    /// From the text of a market file, or a dictionary with the same content.
    #[new]
    fn new(source: &Bound<PyAny>) -> Result<Self> {
        Ok(Self(match source.extract::<String>() {
            Ok(text) => market::Market::read(&text)?,
            Err(_) => market::Market::new(read(source)?)?,
        }))
    }

    /// The names of the quotes, in the order in which `risk` and `hedge` have their numbers.
    #[getter]
    fn quotes(&self) -> Vec<String> {
        self.0.quotes.iter().map(|quote| quote.instrument.to_string()).collect()
    }

    #[getter]
    fn curves(&self) -> Vec<&str> {
        self.0.curve_names().collect()
    }

    /// What one unit of money on a later day is worth on the day of the market.
    fn discount(&self, curve: &str, on: &Bound<PyAny>) -> Result<f64> {
        Ok(self.0.curve(curve)?.discount(day(on)?))
    }

    /// The rate that the market gives to an instrument, such as `SEK STIBOR-3M 7Y`.
    fn fair_rate(&self, instrument: &str) -> Result<f64> {
        self.0.fair_rate(instrument)
    }

    /// The value of one trade, its fair rate, and its change when each quote rises by a hundredth of a percent.
    fn value<'py>(&self, py: Python<'py>, trade: &Bound<PyAny>) -> Result<Bound<'py, PyAny>> {
        write(py, &self.0.value(&read(trade)?)?)
    }

    /// Values a book: the text of a file, or a dictionary with the lists `trade`, `bond` and `floater`.
    fn report<'py>(&self, py: Python<'py>, book: &Bound<PyAny>) -> Result<Bound<'py, PyAny>> {
        let book = match book.extract::<String>() {
            Ok(text) => book::Book::read(&text)?,
            Err(_) => read(book)?,
        };
        write(py, &book.report(&self.0)?)
    }

    /// The price of a floating-rate bond with accrued interest, and the accrued interest.
    fn floater(&self, floater: &Bound<PyAny>, settlement: &Bound<PyAny>, spread: f64) -> Result<(f64, f64)> {
        let floater: bond::Floater = read(floater)?;
        let curve = self.0.curve_until("SEK STIBOR-3M", floater.maturity)?;
        floater.price(day(settlement)?, curve, spread)
    }

    /// What a bond at this clean price pays more than the swap market, in hundredths of a percent.
    fn spreads<'py>(
        &self,
        py: Python<'py>,
        bond: &Bound<PyAny>,
        settlement: &Bound<PyAny>,
        clean: f64,
    ) -> Result<Bound<'py, PyAny>> {
        let bond: bond::Bond = read(bond)?;
        write(py, &bond.spreads(&self.0, &bond.from_clean(day(settlement)?, clean)?)?)
    }
}

/// The price of a bond from its yield, or its yield from its clean price.
#[pyfunction]
#[pyo3(signature = (bond, settlement, *, r#yield=None, clean=None))]
fn bond_price<'py>(
    py: Python<'py>,
    bond: &Bound<PyAny>,
    settlement: &Bound<PyAny>,
    r#yield: Option<f64>,
    clean: Option<f64>,
) -> Result<Bound<'py, PyAny>> {
    let (bond, settlement): (bond::Bond, _) = (read(bond)?, day(settlement)?);
    let price = match (r#yield, clean) {
        (Some(percent), None) => bond.from_yield(settlement, percent)?,
        (None, Some(clean)) => bond.from_clean(settlement, clean)?,
        _ => anyhow::bail!("give either yield or clean"),
    };
    write(py, &price)
}

/// What a bank may ask from someone who leaves a Swedish mortgage before its fixed rate ends, under both rules.
#[pyfunction]
fn compensation<'py>(
    py: Python<'py>,
    mortgage: &Bound<PyAny>,
    rates: &Bound<PyAny>,
) -> Result<Bound<'py, PyAny>> {
    let mortgage: mortgage::Mortgage = read(mortgage)?;
    write(py, &mortgage.compensation(&read(rates)?)?)
}

/// Published overnight rates of a currency, compounded over a period as its central bank does. In percent.
#[pyfunction]
fn average(currency: &str, fixings: &Bound<PyAny>, start: &Bound<PyAny>, end: &Bound<PyAny>) -> Result<f64> {
    let fixings: BTreeMap<Date, f64> = read(fixings)?;
    market::average(currency, &fixings, day(start)?, day(end)?)
}

/// The day, what it pays for a rate of one, and the period of the rate that it depends on.
type Payment = (String, f64, Option<(String, String)>);

/// The payments behind an instrument, for one unit of money: to look at, and to compare with other libraries.
#[pyfunction]
fn payments(instrument: &str, start: &Bound<PyAny>) -> Result<Vec<Payment>> {
    let instrument: instrument::Instrument = instrument.parse()?;
    let payments = instrument.payments(day(start)?, &instrument.curve());
    let period = |growing: instrument::Growing| (growing.from.to_string(), growing.to.to_string());
    Ok(payments.into_iter().map(|p| (p.on.to_string(), p.quoted, p.growing.map(period))).collect())
}

/// Whether banks are open in Sweden, Norway, Denmark or the euro area.
#[pyfunction]
fn is_business_day(calendar: &str, on: &Bound<PyAny>) -> Result<bool> {
    let calendar: calendar::Calendar = serde_json::from_value(calendar.into())?;
    Ok(calendar::is_business_day(day(on)?, &[calendar]))
}

#[pymodule]
fn nordrates(module: &Bound<PyModule>) -> PyResult<()> {
    module.add_class::<Market>()?;
    module.add_function(wrap_pyfunction!(bond_price, module)?)?;
    module.add_function(wrap_pyfunction!(compensation, module)?)?;
    module.add_function(wrap_pyfunction!(average, module)?)?;
    module.add_function(wrap_pyfunction!(payments, module)?)?;
    module.add_function(wrap_pyfunction!(is_business_day, module)?)?;
    Ok(())
}
