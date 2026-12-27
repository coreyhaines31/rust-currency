use currency::{
    format, format_number, format_with, locale_tags, lookup, parse_amount, parse_locale, symbol,
    Display, Error, FormatOptions, Locale, Rounding,
};

fn fmt(s: &str, code: &str, tag: &str) -> String {
    (|| format(parse_amount(s)?, lookup(code)?, parse_locale(tag)?))()
        .unwrap_or_else(|_| "error".to_string())
}

fn fmt_code(s: &str, code: &str, tag: &str) -> String {
    (|| {
        let opts = FormatOptions {
            display: Display::Code,
            ..FormatOptions::new(parse_locale(tag)?)
        };
        format_with(parse_amount(s)?, lookup(code)?, opts)
    })()
    .unwrap_or_else(|_| "error".to_string())
}

#[test]
fn en_us_places_the_symbol_first_with_comma_groups() {
    assert_eq!(fmt("1234.5", "USD", "en-US"), "$1,234.50");
    assert_eq!(fmt("-1234.5", "USD", "en-US"), "-$1,234.50");
    assert_eq!(fmt("0", "USD", "en-US"), "$0.00");
    assert_eq!(fmt("999.995", "USD", "en-US"), "$1,000.00");
    assert_eq!(fmt("1234567.891", "EUR", "en-US"), "€1,234,567.89");
    assert_eq!(fmt("1234.5", "JPY", "en-US"), "¥1,235");
    assert_eq!(fmt("1234.5", "CHF", "en-US"), "CHF\u{a0}1,234.50");
    assert_eq!(fmt("1234.5", "CAD", "en-US"), "CA$1,234.50");
    assert_eq!(fmt("1.2345", "BHD", "en-US"), "BHD\u{a0}1.235");
}

#[test]
fn de_de_puts_the_symbol_after_with_dot_groups() {
    assert_eq!(fmt("1234.5", "EUR", "de-DE"), "1.234,50\u{a0}€");
    assert_eq!(fmt("-1234567.89", "EUR", "de-DE"), "-1.234.567,89\u{a0}€");
    assert_eq!(fmt("12", "USD", "de-DE"), "12,00\u{a0}$");
    assert_eq!(fmt("1500", "JPY", "de-DE"), "1.500\u{a0}¥");
}

#[test]
fn fr_fr_uses_narrow_no_break_space_groups() {
    assert_eq!(fmt("1234.5", "EUR", "fr-FR"), "1\u{202f}234,50\u{a0}€");
    assert_eq!(
        fmt("1234567.89", "USD", "fr-FR"),
        "1\u{202f}234\u{202f}567,89\u{a0}$US"
    );
    assert_eq!(fmt("999", "EUR", "fr-FR"), "999,00\u{a0}€");
}

#[test]
fn ja_jp_formats_yen_with_no_decimals() {
    assert_eq!(fmt("1234.5", "JPY", "ja-JP"), "￥1,235");
    assert_eq!(fmt("-1234567", "JPY", "ja-JP"), "-￥1,234,567");
    assert_eq!(fmt("1234.5", "USD", "ja-JP"), "$1,234.50");
}

#[test]
fn en_in_uses_indian_grouping() {
    assert_eq!(fmt("1234567.89", "INR", "en-IN"), "₹12,34,567.89");
    assert_eq!(fmt("123456789", "INR", "en-IN"), "₹12,34,56,789.00");
    assert_eq!(fmt("1234", "INR", "en-IN"), "₹1,234.00");
    assert_eq!(fmt("123", "INR", "en-IN"), "₹123.00");
    assert_eq!(fmt("12345", "INR", "en-IN"), "₹12,345.00");
    assert_eq!(fmt("-100000", "INR", "en-IN"), "-₹1,00,000.00");
    assert_eq!(fmt("1234.5", "JPY", "en-IN"), "JP¥1,235");
}

#[test]
fn code_display() {
    assert_eq!(fmt_code("1234.5", "USD", "en-US"), "USD\u{a0}1,234.50");
    assert_eq!(fmt_code("1234.5", "EUR", "de-DE"), "1.234,50\u{a0}EUR");
    assert_eq!(
        fmt_code("1234567.89", "INR", "en-IN"),
        "INR\u{a0}12,34,567.89"
    );
}

#[test]
fn rounding_option() {
    let opts = FormatOptions {
        locale: parse_locale("en-IN").unwrap(),
        display: Display::Code,
        rounding: Rounding::HalfEven,
    };
    let inr = lookup("INR").unwrap();
    assert_eq!(
        format_with(parse_amount("1234567.885").unwrap(), inr, opts).unwrap(),
        "INR\u{a0}12,34,567.88"
    );
}

#[test]
fn codes_without_minor_units_keep_their_scale() {
    assert_eq!(fmt("1234.5", "XAU", "en-US"), "XAU\u{a0}1,234.5");
    assert_eq!(fmt("2", "XAU", "de-DE"), "2\u{a0}XAU");
}

#[test]
fn amounts_that_cannot_be_rounded_overflow() {
    let max = parse_amount("79228162514264337593543950335").unwrap();
    assert_eq!(
        format(max, lookup("USD").unwrap(), Locale::EnUs),
        Err(Error::Overflow)
    );
}

#[test]
fn format_number_uses_separators_only() {
    let d = parse_amount("-1234567.5").unwrap();
    assert_eq!(format_number(d, Locale::DeDe), "1.234.567,5");
    assert_eq!(format_number(d, Locale::EnIn), "12,34,567.5");
}

#[test]
fn locale_tags_parse() {
    assert_eq!(parse_locale("EN_us"), Ok(Locale::EnUs));
    assert_eq!(parse_locale("de"), Ok(Locale::DeDe));
    assert_eq!(parse_locale("ja"), Ok(Locale::JaJp));
    assert_eq!(parse_locale("fr"), Ok(Locale::FrFr));
    for tag in locale_tags() {
        assert_eq!(parse_locale(tag).unwrap().tag(), tag);
    }
    assert_eq!(
        parse_locale("pt-BR"),
        Err(Error::UnknownLocale {
            tag: "pt-BR".to_string()
        })
    );
    assert!(parse_locale("in").is_err());
    assert_eq!(fmt("1", "USD", "xx"), "error");
}

#[test]
fn symbols_fall_back_to_the_code() {
    assert_eq!(symbol(lookup("USD").unwrap(), Locale::EnUs), "$");
    assert_eq!(symbol(lookup("KWD").unwrap(), Locale::EnUs), "KWD");
    assert_eq!(symbol(lookup("JPY").unwrap(), Locale::JaJp), "￥");
    assert_eq!(symbol(lookup("XCG").unwrap(), Locale::EnIn), "Cg.");
}
