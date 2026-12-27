use currency::{
    default_rounding, find, from_minor, parse_amount, parse_rounding, round, round_with,
    rounding_names, to_minor, to_minor_rounded, Currency, Error, Rounding,
};

fn cur(code: &str) -> Currency {
    find(code).unwrap()
}

fn amount(s: &str) -> currency::Decimal {
    parse_amount(s).unwrap()
}

fn rounded(s: &str, code: &str, mode: Rounding) -> String {
    parse_amount(s)
        .and_then(|d| round_with(d, cur(code), mode))
        .map_or_else(|_| "error".to_string(), |d| d.to_string())
}

fn reason(s: &str) -> String {
    match parse_amount(s) {
        Err(Error::InvalidAmount { input, reason }) => {
            assert_eq!(input, s);
            reason
        }
        other => panic!("{s:?} parsed as {other:?}"),
    }
}

#[test]
fn parse_keeps_plain_decimals() {
    assert_eq!(amount("12").to_string(), "12");
    assert_eq!(amount("1.50").to_string(), "1.50");
    assert_eq!(amount("-0.5").to_string(), "-0.5");
    assert_eq!(amount("+7.25").to_string(), "7.25");
    assert_eq!(amount("0012.3").to_string(), "12.3");
    assert_eq!(amount("-0").to_string(), "0");
    assert_eq!(amount("-0.00").to_string(), "0.00");
    assert!(!amount("-0.00").is_negative());
}

#[test]
fn parse_rejects_malformed_amounts() {
    for s in [
        "", "-", "abc", "1.", ".5", "1.2.3", "1,000", " 1", "1e5", "--1", "1-", "NaN",
    ] {
        reason(s);
    }
    assert_eq!(reason(""), "empty amount");
    assert_eq!(reason("-"), "expected a digit before the decimal point");
    assert_eq!(reason(".5"), "expected a digit before the decimal point");
    assert_eq!(reason("1."), "expected a digit after the decimal point");
    assert_eq!(reason("1,000"), "unexpected character at position 2");
    assert_eq!(reason("1.2.3"), "unexpected character at position 4");
    assert_eq!(reason("--1"), "unexpected character at position 2");
    assert_eq!(reason("１"), "unexpected character at position 1");
}

#[test]
fn parse_enforces_the_96_bit_and_28_place_limits() {
    assert_eq!(
        reason("0.12345678901234567890123456789"),
        "more than 28 decimal places"
    );
    assert_eq!(
        reason("99999999999999999999999999999999"),
        "amount is too large"
    );
    assert_eq!(
        reason("79228162514264337593543950336"),
        "amount is too large"
    );
    // 2^96 - 1 is the largest mantissa.
    assert_eq!(
        amount("79228162514264337593543950335").to_string(),
        "79228162514264337593543950335"
    );
    assert_eq!(
        amount("0.1234567890123456789012345678").to_string(),
        "0.1234567890123456789012345678"
    );
    // Zero digits beyond the limits are dropped instead of rejected.
    assert_eq!(
        amount("0.10000000000000000000000000000").to_string(),
        "0.1000000000000000000000000000"
    );
    assert_eq!(
        amount("0.000000000000000000000000000000").to_string(),
        "0.0000000000000000000000000000"
    );
    assert_eq!(
        amount("79228162514264337593543950335.0").to_string(),
        "79228162514264337593543950335"
    );
    assert_eq!(
        reason("7922816251426433759354395033.51"),
        "more than 28 decimal places"
    );
}

#[test]
fn default_rounding_is_half_away_from_zero() {
    let mode = default_rounding();
    assert_eq!(mode, Rounding::HalfAwayFromZero);
    assert_eq!(rounded("12.345", "USD", mode), "12.35");
    assert_eq!(rounded("-12.345", "USD", mode), "-12.35");
    assert_eq!(rounded("12.344", "USD", mode), "12.34");
    assert_eq!(rounded("12.3", "USD", mode), "12.30");
    assert_eq!(rounded("0.5", "JPY", mode), "1");
    assert_eq!(rounded("-0.5", "JPY", mode), "-1");
    assert_eq!(rounded("1.2345", "BHD", mode), "1.235");
    assert_eq!(rounded("1.00005", "CLF", mode), "1.0001");
    assert_eq!(
        round(amount("2.675"), cur("USD")).unwrap().to_string(),
        "2.68"
    );
}

#[test]
fn half_even_rounds_ties_to_the_even_digit() {
    assert_eq!(rounded("12.345", "USD", Rounding::HalfEven), "12.34");
    assert_eq!(rounded("12.355", "USD", Rounding::HalfEven), "12.36");
    assert_eq!(rounded("-12.345", "USD", Rounding::HalfEven), "-12.34");
    assert_eq!(rounded("2.5", "JPY", Rounding::HalfEven), "2");
    assert_eq!(rounded("3.5", "JPY", Rounding::HalfEven), "4");
    assert_eq!(rounded("12.3451", "USD", Rounding::HalfEven), "12.35");
}

#[test]
fn other_rounding_modes() {
    assert_eq!(rounded("12.345", "USD", Rounding::HalfTowardZero), "12.34");
    assert_eq!(
        rounded("-12.345", "USD", Rounding::HalfTowardZero),
        "-12.34"
    );
    assert_eq!(rounded("12.341", "USD", Rounding::Ceiling), "12.35");
    assert_eq!(rounded("-12.349", "USD", Rounding::Ceiling), "-12.34");
    assert_eq!(rounded("12.349", "USD", Rounding::Floor), "12.34");
    assert_eq!(rounded("-12.341", "USD", Rounding::Floor), "-12.35");
    assert_eq!(rounded("12.349", "USD", Rounding::TowardZero), "12.34");
    assert_eq!(rounded("-12.349", "USD", Rounding::TowardZero), "-12.34");
    assert_eq!(rounded("12.341", "USD", Rounding::AwayFromZero), "12.35");
    assert_eq!(rounded("-12.341", "USD", Rounding::AwayFromZero), "-12.35");
}

#[test]
fn rounding_to_zero_drops_the_sign() {
    assert_eq!(rounded("-0.001", "USD", default_rounding()), "0.00");
    assert_eq!(rounded("-0.4", "JPY", Rounding::HalfEven), "0");
}

#[test]
fn rounding_a_code_without_minor_units_fails() {
    assert_eq!(rounded("1.5", "XAU", default_rounding()), "error");
}

#[test]
fn rounding_beyond_96_bits_overflows() {
    let max = amount("79228162514264337593543950335");
    assert_eq!(round(max, cur("USD")), Err(Error::Overflow));
    assert_eq!(round(max, cur("JPY")).unwrap(), max);
}

#[test]
fn rounding_names_parse() {
    assert_eq!(parse_rounding("half-even"), Ok(Rounding::HalfEven));
    assert_eq!(parse_rounding("BANKERS"), Ok(Rounding::HalfEven));
    assert_eq!(parse_rounding("half-up"), Ok(Rounding::HalfAwayFromZero));
    assert_eq!(parse_rounding("half-down"), Ok(Rounding::HalfTowardZero));
    assert_eq!(parse_rounding("up"), Ok(Rounding::AwayFromZero));
    assert_eq!(parse_rounding("truncate"), Ok(Rounding::TowardZero));
    assert_eq!(parse_rounding("floor"), Ok(Rounding::Floor));
    for name in rounding_names() {
        assert_eq!(parse_rounding(name).unwrap().name(), name);
    }
    assert_eq!(
        parse_rounding("sideways"),
        Err(Error::UnknownRounding {
            name: "sideways".to_string()
        })
    );
}

#[test]
fn minor_unit_conversion() {
    let usd = cur("USD");
    assert_eq!(to_minor(amount("12.34"), usd), Ok(1234));
    assert_eq!(to_minor(amount("12.3"), usd), Ok(1230));
    assert_eq!(to_minor(amount("-0.07"), usd), Ok(-7));
    assert_eq!(to_minor(amount("1500"), cur("JPY")), Ok(1500));
    assert_eq!(to_minor(amount("1.234"), cur("BHD")), Ok(1234));
    assert_eq!(to_minor(amount("1"), cur("CLF")), Ok(10000));
    assert_eq!(from_minor(1234, usd).unwrap().to_string(), "12.34");
    assert_eq!(from_minor(-5, usd).unwrap().to_string(), "-0.05");
    assert_eq!(from_minor(1500, cur("JPY")).unwrap().to_string(), "1500");
    assert_eq!(from_minor(1234, cur("BHD")).unwrap().to_string(), "1.234");
    assert_eq!(
        from_minor(5, cur("XAU")),
        Err(Error::NoMinorUnits {
            code: "XAU".to_string()
        })
    );
}

#[test]
fn minor_unit_conversion_round_trips() {
    let xs = [0, 1, -1, 99, -100, 1234, 1_000_000, i64::MAX, i64::MIN];
    for code in ["USD", "JPY", "BHD", "CLF"] {
        let c = cur(code);
        for n in xs {
            assert_eq!(to_minor(from_minor(n, c).unwrap(), c), Ok(n), "{n} {code}");
        }
    }
    let usd = cur("USD");
    for s in ["12.34", "-12.34", "0.00", "1500.00"] {
        let d = amount(s);
        let back = from_minor(to_minor(d, usd).unwrap(), usd).unwrap();
        assert_eq!(back.to_string(), s);
    }
}

#[test]
fn inexact_minor_conversion_fails_unless_rounded() {
    let usd = cur("USD");
    assert_eq!(
        to_minor(amount("12.345"), usd),
        Err(Error::InexactAmount {
            code: "USD".to_string(),
            minor_units: 2
        })
    );
    assert_eq!(
        to_minor_rounded(amount("12.345"), usd, Rounding::HalfEven),
        Ok(1234)
    );
    assert_eq!(
        to_minor_rounded(amount("12.345"), usd, default_rounding()),
        Ok(1235)
    );
    assert_eq!(to_minor(amount("12.340"), usd), Ok(1234));
}

#[test]
fn minor_conversion_overflow_fails() {
    let usd = cur("USD");
    assert_eq!(
        to_minor(amount("92233720368547758.08"), usd),
        Err(Error::Overflow)
    );
    assert_eq!(to_minor(amount("-92233720368547758.08"), usd), Ok(i64::MIN));
    assert_eq!(to_minor(amount("92233720368547758.07"), usd), Ok(i64::MAX));
}
