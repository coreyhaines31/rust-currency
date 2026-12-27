//! The bundled data: `data/currencies.tsv`, embedded in the binary at
//! compile time and parsed once on first use. Data: Unicode CLDR 49.1.0 (Unicode License v3)
//! plus ISO 4217 facts encoded by hand; see `data/NOTICE`.

use std::sync::OnceLock;

use crate::{Currency, Kind};

/// `data/currencies.tsv`, byte for byte.
pub(crate) const CURRENCIES_TSV: &str = include_str!("../data/currencies.tsv");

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
