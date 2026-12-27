//! ISO 4217 currency lookup, minor units, exact rounding, and locale-aware amount formatting.
//!
//! ```
//! let usd = currency::lookup("usd")?;
//! let price = currency::parse_amount("12.345")?;
//! let rounded = currency::round(price, usd)?; // half away from zero
//! assert_eq!(rounded.to_string(), "12.35");
//! assert_eq!(currency::to_minor(rounded, usd)?, 1235);
//! assert_eq!(currency::from_minor(1235, usd)?.to_string(), "12.35");
//! assert_eq!(currency::format(rounded, usd, currency::Locale::EnUs)?, "$12.35");
//! # Ok::<(), currency::Error>(())
//! ```
//!
//! All arithmetic is exact base-10 [`Decimal`] arithmetic; nothing uses binary floats. The
//! data is compiled in, so nothing is read from disk or the network at run time.

mod amount;
mod data;
mod decimal;
mod format;

use std::fmt;

pub use amount::{
    default_rounding, from_minor, parse_amount, parse_rounding, round, round_with, rounding_names,
    to_minor, to_minor_rounded,
};
pub use decimal::{Decimal, Rounding};
pub use format::{
    format, format_number, format_with, locale_tags, parse_locale, symbol, Display, FormatOptions,
    Locale,
};

/// What kind of code an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A currency in circulation, such as USD or EUR.
    Circulating,
    /// A fund or unit of account, such as CLF or USN.
    Fund,
    /// A precious metal: XAU, XAG, XPD, XPT.
    Metal,
    /// Another ISO code: bond-market units, SDR, XSU, XUA, XTS (testing) and XXX (no currency).
    Special,
}

impl Kind {
    /// The lower-case name: "circulating", "fund", "metal" or "special".
    pub fn name(self) -> &'static str {
        match self {
            Kind::Circulating => "circulating",
            Kind::Fund => "fund",
            Kind::Metal => "metal",
            Kind::Special => "special",
        }
    }
}

/// One currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Currency {
    /// The upper-case alphabetic code, such as "USD".
    pub code: &'static str,
    /// The three-digit numeric code, with leading zeros, such as "840" or "008".
    pub numeric: &'static str,
    /// The English name, such as "US Dollar".
    pub name: &'static str,
    /// Decimal digits of the minor unit (2 for USD, 0 for JPY), or `None` when the code has
    /// no minor unit (gold, silver, SDR, XXX and the other codes ISO lists as "N.A.").
    pub minor_units: Option<u8>,
    pub kind: Kind,
}

/// Why a currency operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No bundled currency has this code.
    UnknownCurrency { code: String },
    /// The currency has no minor unit, so it cannot be rounded to or counted in one.
    NoMinorUnits { code: String },
    /// The text is not a plain decimal amount.
    InvalidAmount { input: String, reason: String },
    /// The amount has more decimal places than the currency's minor units.
    InexactAmount { code: String, minor_units: u8 },
    /// No rounding mode has this name.
    UnknownRounding { name: String },
    /// No supported locale has this tag.
    UnknownLocale { tag: String },
    /// The result is outside the supported range (96-bit amounts, `i64` minor units).
    Overflow,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownCurrency { code } => write!(f, "unknown currency code {code}"),
            Error::NoMinorUnits { code } => write!(f, "{code} has no minor units"),
            Error::InvalidAmount { input, reason } => {
                write!(f, "invalid amount \"{input}\": {reason}")
            }
            Error::InexactAmount { code, minor_units } => {
                write!(f, "{code} has {minor_units} minor digits")
            }
            Error::UnknownRounding { name } => write!(f, "unknown rounding mode {name}"),
            Error::UnknownLocale { tag } => write!(f, "unsupported locale {tag}"),
            Error::Overflow => f.write_str("amount is out of range"),
        }
    }
}

impl std::error::Error for Error {}

/// The currency with this alphabetic code, ignoring ASCII case, or `None`.
pub fn find(code: &str) -> Option<Currency> {
    if code.len() != 3 {
        return None;
    }
    let upper = code.to_ascii_uppercase();
    let all = data::currencies();
    all.binary_search_by(|c| c.code.cmp(&upper))
        .ok()
        .map(|i| all[i])
}

/// The currency with this alphabetic code, ignoring ASCII case.
pub fn lookup(code: &str) -> Result<Currency, Error> {
    find(code).ok_or_else(|| Error::UnknownCurrency {
        code: code.to_string(),
    })
}

/// The currency with this three-digit numeric code, such as "840"; "8" matches "008".
pub fn find_numeric(numeric: &str) -> Option<Currency> {
    if numeric.is_empty() || numeric.len() > 3 {
        return None;
    }
    let padded = format!("{numeric:0>3}");
    data::currencies()
        .iter()
        .find(|c| c.numeric == padded)
        .copied()
}

/// Every bundled currency, sorted by code.
pub fn all() -> &'static [Currency] {
    data::currencies()
}

/// The minor-unit digits for a code, such as 2 for "usd".
pub fn minor_units(code: &str) -> Result<u8, Error> {
    let c = lookup(code)?;
    c.minor_units.ok_or_else(|| Error::NoMinorUnits {
        code: c.code.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::data;

    #[test]
    fn embedded_data_matches_the_data_files() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/data/");
        let read = |name: &str| std::fs::read_to_string(format!("{dir}{name}")).unwrap();
        assert_eq!(data::CURRENCIES_TSV, read("currencies.tsv"));
        assert_eq!(data::SYMBOLS_TSV, read("symbols.tsv"));
    }
}
