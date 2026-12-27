//! Runs the built `currency` binary and checks stdout, stderr and the exit status.

use std::process::Command;

struct Run {
    status: i32,
    out: String,
    err: String,
}

fn currency(args: &[&str]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_currency"))
        .args(args)
        .output()
        .expect("run currency");
    Run {
        status: o.status.code().expect("exit status"),
        out: String::from_utf8(o.stdout).unwrap(),
        err: String::from_utf8(o.stderr).unwrap(),
    }
}

fn expect(args: &[&str], status: i32, out: &str, err: &str) {
    let r = currency(args);
    assert_eq!(
        (r.status, r.out.as_str(), r.err.as_str()),
        (status, out, err),
        "currency {args:?}"
    );
}

const RUN_HELP: &str = "Run `currency --help` for usage.\n";

#[test]
fn readme_examples() {
    expect(
        &["info", "JPY"],
        0,
        "code: JPY\nnumeric: 392\nname: Japanese Yen\nminor units: 0\nkind: circulating\n",
        "",
    );
    expect(&["round", "12.345", "USD"], 0, "12.35\n", "");
    expect(
        &["round", "12.345", "USD", "--mode", "half-even"],
        0,
        "12.34\n",
        "",
    );
    expect(
        &["format", "1234.5", "EUR", "--locale", "de-DE"],
        0,
        "1.234,50\u{a0}€\n",
        "",
    );
    expect(
        &["format", "1234567.89", "INR", "--locale", "en-IN"],
        0,
        "₹12,34,567.89\n",
        "",
    );
    expect(
        &["format", "-1234.5", "USD", "--code"],
        0,
        "-USD\u{a0}1,234.50\n",
        "",
    );
    expect(&["to-minor", "12.34", "USD"], 0, "1234\n", "");
    expect(&["from-minor", "1500", "JPY"], 0, "1500\n", "");
    expect(&["from-minor", "1500", "USD"], 0, "15.00\n", "");
    expect(
        &["info", "jpy", "--json"],
        0,
        "{\"code\":\"JPY\",\"numeric\":\"392\",\"name\":\"Japanese Yen\",\"minor_units\":0,\"kind\":\"circulating\"}\n",
        "",
    );
}

#[test]
fn list_prints_every_currency() {
    let r = currency(&["list"]);
    assert_eq!(r.status, 0);
    assert_eq!(r.out.lines().count(), 177);
    assert!(r
        .out
        .starts_with("AED\t784\t2\tUnited Arab Emirates Dirham\nAFN\t971\t2\tAfghan Afghani\n"));
    assert!(r.out.contains("\nXAU\t959\tnone\tGold\n"));
    expect(
        &["list", "--kind=metal"],
        0,
        "XAG\t961\tnone\tSilver\nXAU\t959\tnone\tGold\nXPD\t964\tnone\tPalladium\nXPT\t962\tnone\tPlatinum\n",
        "",
    );
    assert_eq!(currency(&["list", "--kind", ""]).out.lines().count(), 177);
    expect(
        &["locales", "--json"],
        0,
        "[\"en-US\",\"de-DE\",\"fr-FR\",\"ja-JP\",\"en-IN\"]\n",
        "",
    );
    expect(&["locales"], 0, "en-US\nde-DE\nfr-FR\nja-JP\nen-IN\n", "");
}

#[test]
fn json_keeps_non_ascii_text() {
    expect(
        &["format", "1234.5", "EUR", "--locale", "fr-FR", "--json"],
        0,
        "{\"formatted\":\"1\u{202f}234,50\u{a0}€\",\"code\":\"EUR\",\"locale\":\"fr-FR\"}\n",
        "",
    );
    expect(
        &["info", "STN", "--json"],
        0,
        "{\"code\":\"STN\",\"numeric\":\"930\",\"name\":\"São Tomé & Príncipe Dobra\",\"minor_units\":2,\"kind\":\"circulating\"}\n",
        "",
    );
    expect(
        &["from-minor", "-5", "USD", "--json"],
        0,
        "{\"amount\":\"-0.05\",\"code\":\"USD\",\"minor\":-5}\n",
        "",
    );
}

#[test]
fn help_goes_to_stdout_without_a_trailing_newline() {
    let help = currency(&["--help"]);
    assert_eq!(help.status, 0);
    assert!(help
        .out
        .starts_with("Usage: currency <command> [arguments] [options]\n"));
    assert!(help.out.ends_with("  currency list --json"));
    assert_eq!(help.err, "");
    for args in [
        &["-h"][..],
        &["help"],
        &["help", "extra"],
        &["format", "--help"],
    ] {
        let r = currency(args);
        assert_eq!(
            (r.status, r.out.as_str()),
            (0, help.out.as_str()),
            "{args:?}"
        );
    }
    let bare = currency(&[]);
    assert_eq!(bare.status, 2);
    assert_eq!(bare.out, "");
    assert_eq!(bare.err, format!("{}\n", help.out));
}

#[test]
fn bad_input_exits_one() {
    expect(
        &["info", "ZZZ"],
        1,
        "",
        "currency: unknown currency code ZZZ\n",
    );
    expect(
        &["round", "1,000", "USD"],
        1,
        "",
        "currency: invalid amount \"1,000\": unexpected character at position 2\n",
    );
    expect(
        &["round", "", "USD"],
        1,
        "",
        "currency: invalid amount \"\": empty amount\n",
    );
    expect(
        &["round", "1", "XAU"],
        1,
        "",
        "currency: XAU has no minor units\n",
    );
    expect(
        &["round", "79228162514264337593543950335", "USD"],
        1,
        "",
        "currency: amount is out of range\n",
    );
    expect(
        &["to-minor", "12.345", "USD"],
        1,
        "",
        "currency: USD has 2 minor digits; pass --mode to round\n",
    );
    expect(
        &["to-minor", "92233720368547758.08", "USD"],
        1,
        "",
        "currency: amount is out of range\n",
    );
    expect(
        &["from-minor", "1.5", "USD"],
        1,
        "",
        "currency: invalid integer \"1.5\"\n",
    );
    expect(
        &["from-minor", "9223372036854775808", "USD"],
        1,
        "",
        "currency: invalid integer \"9223372036854775808\"\n",
    );
    expect(
        &["format", "1", "ABC"],
        1,
        "",
        "currency: unknown currency code ABC\n",
    );
    // The amount is checked before the code, and the code before the mode and locale.
    expect(
        &["round", "abc", "ZZZ", "--mode", "bad"],
        1,
        "",
        "currency: invalid amount \"abc\": unexpected character at position 1\n",
    );
    expect(
        &["format", "1", "ZZZ", "--locale", "pt-BR"],
        1,
        "",
        "currency: unknown currency code ZZZ\n",
    );
    // Trailing ASCII whitespace is trimmed from the message.
    expect(
        &["info", "US "],
        1,
        "",
        "currency: unknown currency code US\n",
    );
}

#[test]
fn bad_usage_exits_two() {
    let usage = |msg: &str| format!("currency: {msg}\n{RUN_HELP}");
    expect(&["bogus"], 2, "", &usage("unknown command bogus"));
    expect(&["info"], 2, "", &usage("info takes one CODE"));
    expect(
        &["info", "USD", "EUR"],
        2,
        "",
        &usage("info takes one CODE"),
    );
    expect(&["list", "x"], 2, "", &usage("list takes no arguments"));
    expect(
        &["locales", "x"],
        2,
        "",
        &usage("locales takes no arguments"),
    );
    expect(&["round", "1"], 2, "", &usage("round takes AMOUNT CODE"));
    expect(
        &["to-minor", "1"],
        2,
        "",
        &usage("to-minor takes AMOUNT CODE"),
    );
    expect(
        &["from-minor", "1"],
        2,
        "",
        &usage("from-minor takes INTEGER CODE"),
    );
    expect(&["format", "1"], 2, "", &usage("format takes AMOUNT CODE"));
    expect(
        &["round", "1", "USD", "--mode", "sideways"],
        2,
        "",
        &usage("unknown rounding mode sideways"),
    );
    expect(
        &["format", "1", "USD", "--locale", "pt-BR"],
        2,
        "",
        &usage("unsupported locale pt-BR (supported: en-US, de-DE, fr-FR, ja-JP, en-IN)"),
    );
    expect(
        &["format", "1", "USD", "--locale"],
        2,
        "",
        &usage("--locale needs a value"),
    );
    expect(
        &["list", "--kind", "coins"],
        2,
        "",
        &usage("unknown kind coins"),
    );
    expect(&["--frob"], 2, "", &usage("unknown option --frob"));
    expect(&["--help", "-x"], 2, "", &usage("unknown option -x"));
    expect(&["-"], 2, "", &usage("unknown command -"));
}

#[test]
fn negative_amounts_are_operands() {
    expect(&["round", "-5", "USD"], 0, "-5.00\n", "");
    expect(
        &["format", "-.5", "USD"],
        1,
        "",
        "currency: invalid amount \"-.5\": expected a digit before the decimal point\n",
    );
}
