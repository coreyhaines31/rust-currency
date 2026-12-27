//! The bundled data: `data/currencies.tsv` and `data/symbols.tsv`, embedded in the binary at
//! compile time and parsed once on first use. Data: Unicode CLDR 49.1.0 (Unicode License v3)
//! plus ISO 4217 facts encoded by hand; see `data/NOTICE`.

use std::sync::OnceLock;

use crate::{Currency, Kind, Locale};

/// `data/currencies.tsv`, byte for byte.
pub(crate) const CURRENCIES_TSV: &str = include_str!("../data/currencies.tsv");
/// `data/symbols.tsv`, byte for byte.
pub(crate) const SYMBOLS_TSV: &str = include_str!("../data/symbols.tsv");

/// The data rows of a TSV file: blank lines and `#` comments skipped, fields split on tabs.
fn rows(tsv: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    tsv.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
}

/// Every bundled currency, sorted by code.
pub(crate) fn currencies() -> &'static [Currency] {
    static CURRENCIES: OnceLock<Vec<Currency>> = OnceLock::new();
    CURRENCIES.get_or_init(|| {
        let mut out: Vec<Currency> = rows(CURRENCIES_TSV)
            .map(|fields| {
                let [code, numeric, minor_units, kind, name] = fields[..] else {
                    panic!("data/currencies.tsv: bad row {fields:?}");
                };
                Currency {
                    code,
                    numeric,
                    name,
                    minor_units: match minor_units {
                        "-" => None,
                        digits => Some(digits.parse().expect("data/currencies.tsv: minor units")),
                    },
                    kind: match kind {
                        "circulating" => Kind::Circulating,
                        "fund" => Kind::Fund,
                        "metal" => Kind::Metal,
                        "special" => Kind::Special,
                        other => panic!("data/currencies.tsv: unknown kind {other}"),
                    },
                }
            })
            .collect();
        out.sort_by(|a, b| a.code.cmp(b.code));
        out
    })
}

/// The CLDR symbol for an upper-case code in a locale, when it differs from the code.
pub(crate) fn symbol(locale: Locale, code: &str) -> Option<&'static str> {
    static SYMBOLS: OnceLock<Vec<(&'static str, &'static str, &'static str)>> = OnceLock::new();
    let table = SYMBOLS.get_or_init(|| {
        let mut out: Vec<_> = rows(SYMBOLS_TSV)
            .map(|fields| {
                let [tag, code, symbol] = fields[..] else {
                    panic!("data/symbols.tsv: bad row {fields:?}");
                };
                (tag, code, symbol)
            })
            .collect();
        out.sort_unstable();
        out
    });
    let key = (locale.tag(), code);
    table
        .binary_search_by(|&(tag, c, _)| (tag, c).cmp(&key))
        .ok()
        .map(|i| table[i].2)
}
