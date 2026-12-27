//! Exact amounts: parsing, rounding to a currency's minor units, and minor-unit integers.

use crate::decimal::DecimalError;
use crate::{Currency, Decimal, Error, Rounding};

/// The rounding mode used when a caller does not pick one: round half away from zero
/// (12.345 -> 12.35, -12.345 -> -12.35), the usual rule for prices and invoices.
pub fn default_rounding() -> Rounding {
    Rounding::HalfAwayFromZero
}

/// Every rounding mode name [`parse_rounding`] accepts, in its canonical spelling.
pub fn rounding_names() -> [&'static str; 7] {
    [
        "half-away-from-zero",
        "half-even",
        "half-toward-zero",
        "away-from-zero",
        "toward-zero",
        "ceiling",
        "floor",
    ]
}

impl Rounding {
    /// The canonical name of a rounding mode, such as "half-even".
    pub fn name(self) -> &'static str {
        match self {
            Rounding::HalfAwayFromZero => "half-away-from-zero",
            Rounding::HalfEven => "half-even",
            Rounding::HalfTowardZero => "half-toward-zero",
            Rounding::AwayFromZero => "away-from-zero",
            Rounding::TowardZero => "toward-zero",
            Rounding::Ceiling => "ceiling",
            Rounding::Floor => "floor",
        }
    }
}

/// A rounding mode by name, ignoring ASCII case. Besides the canonical names it accepts
/// "half-up" (half away from zero), "half-down" (half toward zero), "bankers" (half even),
/// "up" (away from zero), "down" and "truncate" (toward zero).
pub fn parse_rounding(name: &str) -> Result<Rounding, Error> {
    Ok(match name.to_ascii_lowercase().as_str() {
        "half-away-from-zero" | "half-up" => Rounding::HalfAwayFromZero,
        "half-even" | "bankers" => Rounding::HalfEven,
        "half-toward-zero" | "half-down" => Rounding::HalfTowardZero,
        "away-from-zero" | "up" => Rounding::AwayFromZero,
        "toward-zero" | "down" | "truncate" => Rounding::TowardZero,
        "ceiling" => Rounding::Ceiling,
        "floor" => Rounding::Floor,
        _ => {
            return Err(Error::UnknownRounding {
                name: name.to_string(),
            })
        }
    })
}

/// Parses a plain decimal amount: an optional `+` or `-`, one or more ASCII digits, and an
/// optional `.` followed by one or more digits, such as "12", "-0.5" or "1234.50". It rejects
/// empty text, spaces, grouping separators, exponents, "1." and ".5", and amounts with more
/// than 28 decimal places or beyond the 96-bit range. The result keeps the written scale:
/// "1.50" has two decimal places.
pub fn parse_amount(s: &str) -> Result<Decimal, Error> {
    let invalid = |reason: String| Error::InvalidAmount {
        input: s.to_string(),
        reason,
    };
    let bytes = s.as_bytes();
    let Some(&first) = bytes.first() else {
        return Err(invalid("empty amount".to_string()));
    };
    let negative = first == b'-';
    let start = usize::from(negative || first == b'+');
    let (mut int_digits, mut frac_digits, mut seen_dot) = (0, 0, false);
    for (i, &b) in bytes.iter().enumerate().skip(start) {
        match b {
            b'0'..=b'9' if seen_dot => frac_digits += 1,
            b'0'..=b'9' => int_digits += 1,
            b'.' if !seen_dot => seen_dot = true,
            _ => {
                return Err(invalid(format!(
                    "unexpected character at position {}",
                    i + 1
                )))
            }
        }
    }
    if int_digits == 0 {
        return Err(invalid(
            "expected a digit before the decimal point".to_string(),
        ));
    }
    if seen_dot && frac_digits == 0 {
        return Err(invalid(
            "expected a digit after the decimal point".to_string(),
        ));
    }
    let parsed = Decimal::parse_digits_exact(&s[start..]).map_err(|e| {
        invalid(
            match e {
                DecimalError::Overflow => "amount is too large",
                DecimalError::Inexact => "more than 28 decimal places",
            }
            .to_string(),
        )
    })?;
    Ok(if negative { parsed.neg() } else { parsed })
}

/// The minor-unit digits of `c`, or `NoMinorUnits`.
fn digits_of(c: Currency) -> Result<u8, Error> {
    c.minor_units.ok_or_else(|| Error::NoMinorUnits {
        code: c.code.to_string(),
    })
}

fn overflow(_: DecimalError) -> Error {
    Error::Overflow
}

/// Rounds `amount` to the minor units of `c` with [`default_rounding`]; the result always
/// carries exactly that many decimal places ("12.3" USD -> "12.30").
pub fn round(amount: Decimal, c: Currency) -> Result<Decimal, Error> {
    round_with(amount, c, default_rounding())
}

/// Rounds `amount` to the minor units of `c` with `mode`.
pub fn round_with(amount: Decimal, c: Currency, mode: Rounding) -> Result<Decimal, Error> {
    let d = digits_of(c)?;
    amount.rescale(d, mode).map_err(overflow)
}

/// The amount as an integer count of minor units: "12.34" USD -> 1234, "1500" JPY -> 1500.
/// Fails `InexactAmount` when the amount has more decimal places than the currency allows
/// (use [`to_minor_rounded`] to round first) and `Overflow` outside the `i64` range.
pub fn to_minor(amount: Decimal, c: Currency) -> Result<i64, Error> {
    let d = digits_of(c)?;
    let exact = amount.rescale_exact(d).map_err(|e| match e {
        DecimalError::Inexact => Error::InexactAmount {
            code: c.code.to_string(),
            minor_units: d,
        },
        DecimalError::Overflow => Error::Overflow,
    })?;
    exact.mantissa_i64().map_err(overflow)
}

/// Rounds the amount with `mode`, then counts minor units: "12.345" USD half-even -> 1234.
pub fn to_minor_rounded(amount: Decimal, c: Currency, mode: Rounding) -> Result<i64, Error> {
    round_with(amount, c, mode)?
        .mantissa_i64()
        .map_err(overflow)
}

/// The amount for a count of minor units: 1234 USD -> 12.34, 1500 JPY -> 1500.
pub fn from_minor(minor: i64, c: Currency) -> Result<Decimal, Error> {
    Ok(Decimal::from_i64_scale(minor, digits_of(c)?))
}
