//! An exact base-10 number: a 96-bit unsigned mantissa, a sign, and a scale of 0 to 28
//! decimal places. Money never touches binary floating point.

use std::fmt;

/// The largest mantissa, 2^96 - 1.
const MAX_MANTISSA: u128 = (1 << 96) - 1;

/// The largest scale (decimal places).
pub(crate) const MAX_SCALE: u32 = 28;

/// How to round when digits are dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Rounding {
    /// Ties go away from zero: 12.345 -> 12.35, -12.345 -> -12.35.
    #[default]
    HalfAwayFromZero,
    /// Ties go to the even digit (banker's rounding): 12.345 -> 12.34, 12.355 -> 12.36.
    HalfEven,
    /// Ties go toward zero: 12.345 -> 12.34.
    HalfTowardZero,
    /// Any dropped digit rounds away from zero: 12.341 -> 12.35.
    AwayFromZero,
    /// Dropped digits are discarded: 12.349 -> 12.34.
    TowardZero,
    /// Round toward positive infinity.
    Ceiling,
    /// Round toward negative infinity.
    Floor,
}

/// An exact decimal amount, such as `12.345` or `-0.50`.
///
/// It keeps its scale: `1.50` has two decimal places and prints as `1.50`. Zero is never
/// negative, so `-0.00` is `0.00`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Decimal {
    mantissa: u128,
    scale: u8,
    negative: bool,
}

/// Why an exact decimal operation failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DecimalError {
    /// The result does not fit in 96 bits.
    Overflow,
    /// A non-zero digit would be lost.
    Inexact,
}

impl Decimal {
    /// Builds `mantissa * 10^-scale`, clearing the sign of zero.
    fn make(mantissa: u128, scale: u32, negative: bool) -> Result<Decimal, DecimalError> {
        if mantissa > MAX_MANTISSA {
            return Err(DecimalError::Overflow);
        }
        debug_assert!(scale <= MAX_SCALE);
        Ok(Decimal {
            mantissa,
            scale: scale as u8,
            negative: negative && mantissa != 0,
        })
    }

    /// `mantissa * 10^-scale` for an `i64` mantissa; `scale` must be at most 28.
    pub(crate) fn from_i64_scale(mantissa: i64, scale: u8) -> Decimal {
        debug_assert!(u32::from(scale) <= MAX_SCALE);
        Decimal {
            mantissa: u128::from(mantissa.unsigned_abs()),
            scale,
            negative: mantissa < 0,
        }
    }

    /// Parses ASCII digits with at most one `.`, without a sign and without rounding. The
    /// caller has already checked the syntax. Digits that do not fit in 96 bits must all be
    /// zero, and more than 28 decimal places are only accepted when the extra ones are zero.
    pub(crate) fn parse_digits_exact(body: &str) -> Result<Decimal, DecimalError> {
        let mut mantissa: u128 = 0;
        let mut seen_nonzero = false;
        let mut full = false;
        let mut dropped: u32 = 0;
        let mut dropped_nonzero = false;
        let mut frac_digits: u32 = 0;
        let mut seen_dot = false;
        for b in body.bytes() {
            if b == b'.' {
                seen_dot = true;
                continue;
            }
            let d = u128::from(b - b'0');
            if seen_dot {
                frac_digits += 1;
            }
            if !seen_nonzero && d == 0 {
                continue;
            }
            seen_nonzero = true;
            let next = mantissa * 10 + d;
            if full || next > MAX_MANTISSA {
                full = true;
                dropped += 1;
                dropped_nonzero |= d != 0;
            } else {
                mantissa = next;
            }
        }
        if mantissa == 0 {
            return Decimal::make(0, frac_digits.min(MAX_SCALE), false);
        }
        // The value is mantissa * 10^(dropped - frac_digits), plus the dropped digits.
        if dropped > frac_digits {
            return Err(DecimalError::Overflow);
        }
        if dropped_nonzero {
            return Err(DecimalError::Inexact);
        }
        let scale = frac_digits - dropped;
        if scale <= MAX_SCALE {
            return Decimal::make(mantissa, scale, false);
        }
        let extra = scale - MAX_SCALE;
        if extra >= 29 {
            return Err(DecimalError::Inexact);
        }
        let divisor = 10u128.pow(extra);
        if mantissa % divisor != 0 {
            return Err(DecimalError::Inexact);
        }
        Decimal::make(mantissa / divisor, MAX_SCALE, false)
    }

    /// The number of decimal places.
    pub fn scale(self) -> u8 {
        self.scale
    }

    /// Whether the amount is below zero. Zero is never negative.
    pub fn is_negative(self) -> bool {
        self.negative
    }

    /// Whether the amount is zero, at any scale.
    pub fn is_zero(self) -> bool {
        self.mantissa == 0
    }

    /// The signed mantissa: `12.34` is `1234` (with scale 2).
    pub fn mantissa(self) -> i128 {
        let m = self.mantissa as i128;
        if self.negative {
            -m
        } else {
            m
        }
    }

    /// The amount with its sign flipped; zero stays zero.
    pub(crate) fn neg(self) -> Decimal {
        Decimal {
            negative: !self.negative && self.mantissa != 0,
            ..self
        }
    }

    /// The amount without its sign.
    pub(crate) fn abs(self) -> Decimal {
        Decimal {
            negative: false,
            ..self
        }
    }

    /// The amount with exactly `scale` decimal places, rounding with `mode` when digits are
    /// dropped and padding with zeros when digits are added.
    pub(crate) fn rescale(self, scale: u8, mode: Rounding) -> Result<Decimal, DecimalError> {
        let target = u32::from(scale);
        let current = u32::from(self.scale);
        if target >= current {
            return self.pad_to(target);
        }
        let divisor = 10u128.pow(current - target);
        let quotient = self.mantissa / divisor;
        let remainder = self.mantissa % divisor;
        let up = remainder != 0 && {
            let half = divisor / 2;
            match mode {
                Rounding::HalfEven => remainder > half || (remainder == half && quotient % 2 == 1),
                Rounding::HalfAwayFromZero => remainder >= half,
                Rounding::HalfTowardZero => remainder > half,
                Rounding::AwayFromZero => true,
                Rounding::TowardZero => false,
                Rounding::Ceiling => !self.negative,
                Rounding::Floor => self.negative,
            }
        };
        Decimal::make(quotient + u128::from(up), target, self.negative)
    }

    /// The amount with exactly `scale` decimal places, failing `Inexact` when a non-zero
    /// digit would be dropped.
    pub(crate) fn rescale_exact(self, scale: u8) -> Result<Decimal, DecimalError> {
        let target = u32::from(scale);
        let current = u32::from(self.scale);
        if target >= current {
            return self.pad_to(target);
        }
        let divisor = 10u128.pow(current - target);
        if self.mantissa % divisor != 0 {
            return Err(DecimalError::Inexact);
        }
        Decimal::make(self.mantissa / divisor, target, self.negative)
    }

    /// Adds trailing zeros up to `target` decimal places (`target >= self.scale`).
    fn pad_to(self, target: u32) -> Result<Decimal, DecimalError> {
        let factor = 10u128.pow(target - u32::from(self.scale));
        let mantissa = self
            .mantissa
            .checked_mul(factor)
            .ok_or(DecimalError::Overflow)?;
        Decimal::make(mantissa, target, self.negative)
    }

    /// The signed mantissa as an `i64`, or `Overflow` outside its range.
    pub(crate) fn mantissa_i64(self) -> Result<i64, DecimalError> {
        i64::try_from(self.mantissa()).map_err(|_| DecimalError::Overflow)
    }
}

impl fmt::Display for Decimal {
    /// Plain decimal notation that keeps the scale: `12.30`, `-0.05`, `1500`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = self.mantissa.to_string();
        let scale = usize::from(self.scale);
        let mut out = String::with_capacity(digits.len() + 3);
        if self.negative {
            out.push('-');
        }
        if scale == 0 {
            out.push_str(&digits);
        } else if digits.len() > scale {
            let (int_part, frac_part) = digits.split_at(digits.len() - scale);
            out.push_str(int_part);
            out.push('.');
            out.push_str(frac_part);
        } else {
            out.push_str("0.");
            out.extend(std::iter::repeat_n('0', scale - digits.len()));
            out.push_str(&digits);
        }
        f.write_str(&out)
    }
}
