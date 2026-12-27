use currency::{all, find, find_numeric, lookup, minor_units, Error, Kind};

fn digits(code: &str) -> u8 {
    minor_units(code).unwrap_or(99)
}

#[test]
fn minor_units_for_common_currencies() {
    for (code, want) in [
        ("USD", 2),
        ("EUR", 2),
        ("JPY", 0),
        ("KRW", 0),
        ("BHD", 3),
        ("KWD", 3),
        ("TND", 3),
        ("CLF", 4),
        ("UYW", 4),
        ("IQD", 3),
        ("HUF", 2),
    ] {
        assert_eq!(digits(code), want, "{code}");
    }
}

#[test]
fn lookup_ignores_ascii_case() {
    let a = lookup("usd").unwrap();
    let b = lookup("UsD").unwrap();
    assert_eq!(a.code, "USD");
    assert_eq!(b.code, "USD");
    assert_eq!(a.numeric, "840");
    assert_eq!(a.name, "US Dollar");
    assert_eq!(a.kind, Kind::Circulating);
}

#[test]
fn unknown_codes_are_rejected() {
    assert!(find("ZZZ").is_none());
    assert!(find("").is_none());
    assert!(find("US").is_none());
    assert!(find("USDX").is_none());
    assert!(find("CNH").is_none());
    assert_eq!(
        lookup("abc"),
        Err(Error::UnknownCurrency {
            code: "abc".to_string()
        })
    );
}

#[test]
fn funds_and_metals_are_included() {
    let gold = lookup("xau").unwrap();
    assert_eq!(gold.kind, Kind::Metal);
    assert_eq!(gold.minor_units, None);
    assert_eq!(gold.numeric, "959");
    assert_eq!(lookup("CLF").unwrap().kind, Kind::Fund);
    assert_eq!(
        minor_units("XAU"),
        Err(Error::NoMinorUnits {
            code: "XAU".to_string()
        })
    );
    assert_eq!(
        minor_units("ZZZ"),
        Err(Error::UnknownCurrency {
            code: "ZZZ".to_string()
        })
    );
}

#[test]
fn numeric_lookup_pads_with_zeros() {
    assert_eq!(find_numeric("8").unwrap().code, "ALL");
    assert_eq!(find_numeric("008").unwrap().code, "ALL");
    assert_eq!(find_numeric("840").unwrap().code, "USD");
    assert!(find_numeric("1234").is_none());
    assert!(find_numeric("").is_none());
    assert!(find_numeric("001").is_none());
}

#[test]
fn all_lists_every_currency_sorted_and_unique() {
    let xs = all();
    assert_eq!(xs.len(), 177);
    for pair in xs.windows(2) {
        assert!(pair[0].code < pair[1].code);
    }
    let count = |k: Kind| xs.iter().filter(|c| c.kind == k).count();
    assert_eq!(count(Kind::Circulating), 155);
    assert_eq!(count(Kind::Fund), 9);
    assert_eq!(count(Kind::Metal), 4);
    assert_eq!(count(Kind::Special), 9);
}
