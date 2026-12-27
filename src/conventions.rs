//! The table in `data/conventions.toml`, as types.

use crate::calendar::{Calendar, DayCount};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conventions {
    pub calendar: Calendar,
    pub spot: i32,
    pub fixed: DayCount,
    pub overnight: Overnight,
    pub term: Vec<Term>,
}

/// The rate for one night, such as SWESTR.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overnight {
    pub name: String,
    pub count: DayCount,
    pub delay: i32,
}

/// A rate for some months, such as STIBOR.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    pub name: String,
    pub months: i32,
    pub count: DayCount,
}

static TABLE: LazyLock<BTreeMap<String, Conventions>> = LazyLock::new(|| {
    toml::from_str(include_str!("../data/conventions.toml")).expect("a test reads this file")
});

pub fn conventions(currency: &str) -> Result<&'static Conventions> {
    TABLE.get(currency).with_context(|| {
        format!(
            "no conventions for \"{currency}\", only for {}",
            TABLE.keys().cloned().collect::<Vec<_>>().join(", ")
        )
    })
}
