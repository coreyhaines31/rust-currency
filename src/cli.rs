//! The `currency` command: look up, round, convert and format amounts.

use currency::{Currency, Decimal, Display, Error, FormatOptions, Rounding};

/// What a command printed and the exit status: 0 success, 1 bad input, 2 bad usage.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub status: u8,
    pub out: String,
    pub err: String,
}

const USAGE: &str = "\
Usage: currency <command> [arguments] [options]

Commands:
  info CODE                    Show a currency: code, numeric code, name, minor units
  list [--kind KIND]           List every currency (KIND: circulating, fund, metal, special)
  round AMOUNT CODE            Round AMOUNT to the currency's minor units
  to-minor AMOUNT CODE         Convert AMOUNT to an integer count of minor units
  from-minor INTEGER CODE      Convert a count of minor units back to an amount
  format AMOUNT CODE           Format AMOUNT for a locale
  locales                      List the supported locales
  help                         Show this help

Options:
  --json                       Print JSON instead of text
  --locale TAG                 format: en-US (default), de-DE, fr-FR, ja-JP, en-IN
  --code                       format: show the code (USD) instead of the symbol ($)
  --mode MODE                  round, format, to-minor: half-away-from-zero (default for
                               round and format), half-even, half-toward-zero,
                               away-from-zero, toward-zero, ceiling, floor. to-minor
                               fails on extra decimal places unless a mode is given.
  -h, --help                   Show this help

AMOUNT is a plain decimal such as 12.34 or -0.5 (no grouping, no exponent).
Exit status: 0 on success, 1 on bad input such as an unknown code, 2 on bad usage.

Examples:
  currency info JPY
  currency round 12.345 USD
  currency format 1234.5 EUR --locale de-DE
  currency format 1234567.89 INR --locale en-IN
  currency list --json";

/// Parsed flags and operands.
#[derive(Default)]
struct Args {
    operands: Vec<String>,
    json: bool,
    help: bool,
    show_code: bool,
    locale: Option<String>,
    mode: Option<String>,
    kind: Option<String>,
}

fn ok(out: String) -> Outcome {
    Outcome {
        status: 0,
        out,
        err: String::new(),
    }
}

fn bad_input(msg: impl std::fmt::Display) -> Outcome {
    Outcome {
        status: 1,
        out: String::new(),
        err: format!("currency: {msg}\n"),
    }
}

fn bad_usage(msg: impl std::fmt::Display) -> Outcome {
    Outcome {
        status: 2,
        out: String::new(),
        err: format!("currency: {msg}\nRun `currency --help` for usage.\n"),
    }
}

/// A JSON string literal for `s`.
fn js(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Splits argv into operands and flags. Fails with the usage error text.
fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut a = Args::default();
    let mut iter = argv.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--json" => a.json = true,
            "-h" | "--help" => a.help = true,
            "--code" => a.show_code = true,
            "--locale" | "--mode" | "--kind" => {
                let value = iter.next().ok_or_else(|| format!("{arg} needs a value"))?;
                let slot = match arg.as_str() {
                    "--locale" => &mut a.locale,
                    "--mode" => &mut a.mode,
                    _ => &mut a.kind,
                };
                *slot = Some(value.clone());
            }
            s if s.starts_with("--locale=") => a.locale = Some(s.replace("--locale=", "")),
            s if s.starts_with("--mode=") => a.mode = Some(s.replace("--mode=", "")),
            s if s.starts_with("--kind=") => a.kind = Some(s.replace("--kind=", "")),
            s if s.starts_with('-') && s.len() > 1 && !is_number_start(s) => {
                return Err(format!("unknown option {s}"));
            }
            _ => a.operands.push(arg.clone()),
        }
    }
    Ok(a)
}

/// Whether an argument that starts with `-` is a negative number such as -12.5.
fn is_number_start(arg: &str) -> bool {
    matches!(arg.as_bytes().get(1), Some(b'0'..=b'9' | b'.'))
}

/// Runs the command line `argv` (without the program name) and returns what to print.
pub fn run(argv: &[String]) -> Outcome {
    let a = match parse_args(argv) {
        Ok(a) => a,
        Err(msg) => return bad_usage(msg),
    };
    if a.help {
        return ok(USAGE.to_string());
    }
    let Some(cmd) = a.operands.first() else {
        return Outcome {
            status: 2,
            out: String::new(),
            err: USAGE.to_string(),
        };
    };
    let n = a.operands.len() - 1;
    let result = match cmd.as_str() {
        "help" => Ok(ok(USAGE.to_string())),
        "info" if n == 1 => info(&a),
        "info" => Err(bad_usage("info takes one CODE")),
        "list" if n == 0 => list(&a),
        "list" => Err(bad_usage("list takes no arguments")),
        "locales" if n == 0 => Ok(locales(&a)),
        "locales" => Err(bad_usage("locales takes no arguments")),
        "round" if n == 2 => round(&a),
        "round" => Err(bad_usage("round takes AMOUNT CODE")),
        "to-minor" if n == 2 => to_minor(&a),
        "to-minor" => Err(bad_usage("to-minor takes AMOUNT CODE")),
        "from-minor" if n == 2 => from_minor(&a),
        "from-minor" => Err(bad_usage("from-minor takes INTEGER CODE")),
        "format" if n == 2 => format(&a),
        "format" => Err(bad_usage("format takes AMOUNT CODE")),
        _ => Err(bad_usage(format_args!("unknown command {cmd}"))),
    };
    result.unwrap_or_else(|o| o)
}

/// A command's result: the success outcome, or the failure outcome to print instead.
type Step<T> = Result<T, Outcome>;

/// The outcome for a library error in a command that reads amounts and codes.
fn failed(e: Error) -> Outcome {
    match e {
        Error::UnknownRounding { .. } => bad_usage(e),
        Error::UnknownLocale { tag } => bad_usage(format_args!(
            "unsupported locale {tag} (supported: en-US, de-DE, fr-FR, ja-JP, en-IN)"
        )),
        Error::InexactAmount { .. } => bad_input(format_args!("{e}; pass --mode to round")),
        _ => bad_input(e),
    }
}

fn minor_text(c: Currency) -> String {
    c.minor_units.map_or("none".to_string(), |d| d.to_string())
}

fn minor_json(c: Currency) -> String {
    c.minor_units.map_or("null".to_string(), |d| d.to_string())
}

fn currency_json(c: Currency) -> String {
    format!(
        "{{\"code\":{},\"numeric\":{},\"name\":{},\"minor_units\":{},\"kind\":{}}}",
        js(c.code),
        js(c.numeric),
        js(c.name),
        minor_json(c),
        js(c.kind.name())
    )
}

fn currency_of(code: &str) -> Step<Currency> {
    currency::lookup(code).map_err(failed)
}

fn amount_of(s: &str) -> Step<Decimal> {
    currency::parse_amount(s).map_err(failed)
}

fn mode_of(a: &Args) -> Step<Rounding> {
    match &a.mode {
        Some(name) => currency::parse_rounding(name).map_err(failed),
        None => Ok(currency::default_rounding()),
    }
}

fn info(a: &Args) -> Step<Outcome> {
    let c = currency_of(&a.operands[1])?;
    if a.json {
        return Ok(ok(format!("{}\n", currency_json(c))));
    }
    Ok(ok(format!(
        "code: {}\nnumeric: {}\nname: {}\nminor units: {}\nkind: {}\n",
        c.code,
        c.numeric,
        c.name,
        minor_text(c),
        c.kind.name()
    )))
}

fn list(a: &Args) -> Step<Outcome> {
    let kind = a.kind.as_deref().unwrap_or("");
    if !kind.is_empty() && !["circulating", "fund", "metal", "special"].contains(&kind) {
        return Err(bad_usage(format_args!("unknown kind {kind}")));
    }
    let selected = currency::all()
        .iter()
        .filter(|c| kind.is_empty() || c.kind.name() == kind);
    let out = if a.json {
        let items: Vec<String> = selected.map(|&c| currency_json(c)).collect();
        format!("[{}]\n", items.join(","))
    } else {
        let lines: Vec<String> = selected
            .map(|&c| format!("{}\t{}\t{}\t{}\n", c.code, c.numeric, minor_text(c), c.name))
            .collect();
        lines.concat()
    };
    Ok(ok(out))
}

fn locales(a: &Args) -> Outcome {
    let tags = currency::locale_tags();
    if a.json {
        let items: Vec<String> = tags.iter().map(|t| js(t)).collect();
        return ok(format!("[{}]\n", items.join(",")));
    }
    ok(tags
        .iter()
        .map(|t| format!("{t}\n"))
        .collect::<Vec<_>>()
        .concat())
}

fn round(a: &Args) -> Step<Outcome> {
    let amount = amount_of(&a.operands[1])?;
    let c = currency_of(&a.operands[2])?;
    let mode = mode_of(a)?;
    let text = currency::round_with(amount, c, mode)
        .map_err(failed)?
        .to_string();
    if a.json {
        return Ok(ok(format!(
            "{{\"amount\":{},\"code\":{},\"minor_units\":{},\"mode\":{}}}\n",
            js(&text),
            js(c.code),
            minor_json(c),
            js(mode.name())
        )));
    }
    Ok(ok(format!("{text}\n")))
}

fn to_minor(a: &Args) -> Step<Outcome> {
    let amount = amount_of(&a.operands[1])?;
    let c = currency_of(&a.operands[2])?;
    let mode = mode_of(a)?;
    let n = if a.mode.is_some() {
        currency::to_minor_rounded(amount, c, mode)
    } else {
        currency::to_minor(amount, c)
    }
    .map_err(failed)?;
    if a.json {
        return Ok(ok(format!(
            "{{\"minor\":{n},\"code\":{},\"minor_units\":{}}}\n",
            js(c.code),
            minor_json(c)
        )));
    }
    Ok(ok(format!("{n}\n")))
}

fn from_minor(a: &Args) -> Step<Outcome> {
    let raw = &a.operands[1];
    let n: i64 = raw
        .parse()
        .map_err(|_| bad_input(format_args!("invalid integer \"{raw}\"")))?;
    let c = currency_of(&a.operands[2])?;
    let text = currency::from_minor(n, c).map_err(failed)?.to_string();
    if a.json {
        return Ok(ok(format!(
            "{{\"amount\":{},\"code\":{},\"minor\":{n}}}\n",
            js(&text),
            js(c.code)
        )));
    }
    Ok(ok(format!("{text}\n")))
}

fn format(a: &Args) -> Step<Outcome> {
    let amount = amount_of(&a.operands[1])?;
    let c = currency_of(&a.operands[2])?;
    let mode = mode_of(a)?;
    let locale = currency::parse_locale(a.locale.as_deref().unwrap_or("en-US")).map_err(failed)?;
    let display = if a.show_code {
        Display::Code
    } else {
        Display::Symbol
    };
    let opts = FormatOptions {
        locale,
        display,
        rounding: mode,
    };
    let text = currency::format_with(amount, c, opts).map_err(failed)?;
    if a.json {
        return Ok(ok(format!(
            "{{\"formatted\":{},\"code\":{},\"locale\":{}}}\n",
            js(&text),
            js(c.code),
            js(locale.tag())
        )));
    }
    Ok(ok(format!("{text}\n")))
}

#[cfg(test)]
mod tests {
    use super::run;

    fn run_args(args: &[&str]) -> super::Outcome {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        run(&argv)
    }

    fn out(args: &[&str]) -> String {
        run_args(args).out
    }

    fn status(args: &[&str]) -> u8 {
        run_args(args).status
    }

    #[test]
    fn examples_succeed() {
        assert_eq!(
            out(&["info", "JPY"]),
            "code: JPY\nnumeric: 392\nname: Japanese Yen\nminor units: 0\nkind: circulating\n"
        );
        assert_eq!(out(&["round", "12.345", "USD"]), "12.35\n");
        assert_eq!(
            out(&["format", "1234.5", "EUR", "--locale", "de-DE"]),
            "1.234,50\u{a0}€\n"
        );
        assert_eq!(
            out(&["format", "1234567.89", "INR", "--locale", "en-IN"]),
            "₹12,34,567.89\n"
        );
        assert_eq!(out(&["format", "-1234.5", "USD"]), "-$1,234.50\n");
        assert_eq!(out(&["to-minor", "12.34", "usd"]), "1234\n");
        assert_eq!(out(&["from-minor", "1500", "JPY"]), "1500\n");
        assert_eq!(out(&["from-minor", "-5", "USD"]), "-0.05\n");
        assert_eq!(status(&["list"]), 0);
        assert_eq!(status(&["locales"]), 0);
    }

    #[test]
    fn json_output() {
        assert_eq!(
            out(&["info", "usd", "--json"]),
            "{\"code\":\"USD\",\"numeric\":\"840\",\"name\":\"US Dollar\",\"minor_units\":2,\"kind\":\"circulating\"}\n"
        );
        assert_eq!(
            out(&["info", "XAU", "--json"]),
            "{\"code\":\"XAU\",\"numeric\":\"959\",\"name\":\"Gold\",\"minor_units\":null,\"kind\":\"metal\"}\n"
        );
        assert_eq!(
            out(&["--json", "round", "12.345", "USD", "--mode", "half-even"]),
            "{\"amount\":\"12.34\",\"code\":\"USD\",\"minor_units\":2,\"mode\":\"half-even\"}\n"
        );
        assert_eq!(
            out(&["to-minor", "1.5", "JPY", "--mode=half-even", "--json"]),
            "{\"minor\":2,\"code\":\"JPY\",\"minor_units\":0}\n"
        );
        let listed = out(&["list", "--json", "--kind", "metal"]);
        assert!(listed.starts_with("[{\"code\":\"XAG\""));
        assert!(listed.ends_with("]\n"));
        let all = out(&["list", "--json"]);
        assert_eq!(all.matches("{\"code\":").count(), 177);
        assert!(all.ends_with(
            "{\"code\":\"ZWG\",\"numeric\":\"924\",\"name\":\"Zimbabwean Gold\",\"minor_units\":2,\"kind\":\"circulating\"}]\n"
        ));
    }

    #[test]
    fn help_exits_zero() {
        assert_eq!(status(&["--help"]), 0);
        assert_eq!(status(&["-h"]), 0);
        assert_eq!(status(&["help"]), 0);
        assert_eq!(status(&["format", "--help"]), 0);
        assert!(out(&["--help"]).contains("Usage: currency"));
    }

    #[test]
    fn bad_input_exits_one() {
        assert_eq!(status(&["info", "ZZZ"]), 1);
        assert_eq!(status(&["round", "1,000", "USD"]), 1);
        assert_eq!(status(&["round", "abc", "USD"]), 1);
        assert_eq!(status(&["round", "1.", "USD"]), 1);
        assert_eq!(status(&["round", "1", "XAU"]), 1);
        assert_eq!(status(&["to-minor", "12.345", "USD"]), 1);
        assert_eq!(status(&["from-minor", "1.5", "USD"]), 1);
        assert_eq!(status(&["format", "1", "ABC"]), 1);
        assert_eq!(
            run_args(&["info", "ZZZ"]).err,
            "currency: unknown currency code ZZZ\n"
        );
        assert_eq!(out(&["info", "ZZZ"]), "");
    }

    #[test]
    fn bad_usage_exits_two() {
        assert_eq!(status(&[]), 2);
        assert_eq!(status(&["bogus"]), 2);
        assert_eq!(status(&["info"]), 2);
        assert_eq!(status(&["info", "USD", "EUR"]), 2);
        assert_eq!(status(&["round", "1", "USD", "--mode", "sideways"]), 2);
        assert_eq!(status(&["format", "1", "USD", "--locale", "pt-BR"]), 2);
        assert_eq!(status(&["format", "1", "USD", "--locale"]), 2);
        assert_eq!(status(&["list", "--kind", "coins"]), 2);
        assert_eq!(status(&["--frob"]), 2);
    }
}
