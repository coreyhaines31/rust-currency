//! Locale formatting of amounts, from a small built-in table of CLDR 49.1 patterns.

use crate::{data, round_with, Currency, Decimal, Error, Rounding};

/// A supported formatting locale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Locale {
    /// `¤#,##0.00`: $1,234.50
    EnUs,
    /// `#,##0.00 ¤`, `.` groups and `,` decimals: 1.234,50 €
    DeDe,
    /// `#,##0.00 ¤`, narrow no-break space groups and `,` decimals: 1 234,50 €
    FrFr,
    /// `¤#,##0.00`: ￥1,235
    JaJp,
    /// `¤#,##,##0.00`, Indian grouping: ₹12,34,567.89
    EnIn,
}

/// Whether to show the currency's symbol ($, €) or its code (USD, EUR).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Display {
    #[default]
    Symbol,
    Code,
}

/// How [`format_with`] lays out an amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FormatOptions {
    pub locale: Locale,
    pub display: Display,
    pub rounding: Rounding,
}

impl FormatOptions {
    /// Options for `locale` with the symbol and half-away-from-zero rounding.
    pub fn new(locale: Locale) -> FormatOptions {
        FormatOptions {
            locale,
            display: Display::Symbol,
            rounding: Rounding::HalfAwayFromZero,
        }
    }
}

/// U+00A0 NO-BREAK SPACE, between the number and a symbol or code.
const NBSP: &str = "\u{00A0}";
/// U+202F NARROW NO-BREAK SPACE, the fr-FR group separator.
const NNBSP: &str = "\u{202F}";

/// Every supported locale tag, in canonical spelling.
pub fn locale_tags() -> [&'static str; 5] {
    ["en-US", "de-DE", "fr-FR", "ja-JP", "en-IN"]
}

impl Locale {
    /// The canonical BCP 47 tag, such as "de-DE".
    pub fn tag(self) -> &'static str {
        match self {
            Locale::EnUs => "en-US",
            Locale::DeDe => "de-DE",
            Locale::FrFr => "fr-FR",
            Locale::JaJp => "ja-JP",
            Locale::EnIn => "en-IN",
        }
    }
}

/// A locale by tag, ignoring ASCII case and accepting `_` for `-`: "en-US", "de_de".
/// The bare languages "en", "de", "fr" and "ja" mean en-US, de-DE, fr-FR and ja-JP.
pub fn parse_locale(tag: &str) -> Result<Locale, Error> {
    Ok(match tag.replace('_', "-").to_ascii_lowercase().as_str() {
        "en-us" | "en" => Locale::EnUs,
        "de-de" | "de" => Locale::DeDe,
        "fr-fr" | "fr" => Locale::FrFr,
        "ja-jp" | "ja" => Locale::JaJp,
        "en-in" => Locale::EnIn,
        _ => {
            return Err(Error::UnknownLocale {
                tag: tag.to_string(),
            })
        }
    })
}

/// The locale's symbol for a currency (CLDR), or the code when CLDR has none.
pub fn symbol(c: Currency, locale: Locale) -> &'static str {
    data::symbol(locale, c.code).unwrap_or(c.code)
}

/// Formats an amount for a locale with the currency symbol, rounding half away from zero
/// to the currency's minor units: `format(1234.5, EUR, Locale::DeDe)` is "1.234,50 €".
pub fn format(amount: Decimal, c: Currency, locale: Locale) -> Result<String, Error> {
    format_with(amount, c, FormatOptions::new(locale))
}

/// Formats an amount with explicit options. The amount is rounded to the currency's minor
/// units with `opts.rounding`; a code without minor units (XAU, XXX) keeps the amount's
/// own decimal places. Fails only with `Overflow`.
pub fn format_with(amount: Decimal, c: Currency, opts: FormatOptions) -> Result<String, Error> {
    let value = if c.minor_units.is_some() {
        round_with(amount, c, opts.rounding)?
    } else {
        amount
    };
    let mark = match opts.display {
        Display::Symbol => symbol(c, opts.locale),
        Display::Code => c.code,
    };
    let number = format_number(value, opts.locale);
    let mut out = String::new();
    if value.is_negative() {
        out.push('-');
    }
    match opts.locale {
        Locale::DeDe | Locale::FrFr => {
            out.push_str(&number);
            out.push_str(NBSP);
            out.push_str(mark);
        }
        Locale::EnUs | Locale::JaJp | Locale::EnIn => {
            out.push_str(mark);
            if needs_space(mark) {
                out.push_str(NBSP);
            }
            out.push_str(&number);
        }
    }
    Ok(out)
}

/// The unsigned number with the locale's group and decimal separators: "1.234,50".
pub fn format_number(value: Decimal, locale: Locale) -> String {
    let text = value.abs().to_string();
    let (int_part, frac_part) = match text.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (text.as_str(), None),
    };
    let (group, point) = match locale {
        Locale::EnUs | Locale::JaJp | Locale::EnIn => (",", "."),
        Locale::DeDe => (".", ","),
        Locale::FrFr => (NNBSP, ","),
    };
    let indian = locale == Locale::EnIn;
    let n = int_part.len();
    let mut out = String::with_capacity(text.len() + n / 2 * NNBSP.len());
    for (i, digit) in int_part.chars().enumerate() {
        if i > 0 && is_group_break(n - i, indian) {
            out.push_str(group);
        }
        out.push(digit);
    }
    if let Some(frac) = frac_part {
        out.push_str(point);
        out.push_str(frac);
    }
    out
}

/// Whether a group separator goes before the digit with `left` digits left to write.
/// Western grouping puts one every 3 digits; Indian grouping puts one before the last 3
/// digits and then every 2.
fn is_group_break(left: usize, indian: bool) -> bool {
    match left {
        0..=2 => false,
        3 => true,
        _ if indian => (left - 3) % 2 == 0,
        _ => left % 3 == 0,
    }
}

/// Whether a prefix mark needs a no-break space before the digits (CLDR currencySpacing):
/// a mark ending in an ASCII letter or punctuation does ("CHF 12.00", "Cg. 12.00"), one
/// ending in `$` or a non-ASCII currency sign does not ("$12.00", "CA$12.00", "₹12.00").
fn needs_space(mark: &str) -> bool {
    mark.bytes().last().is_some_and(|b| b < 128 && b != b'$')
}
