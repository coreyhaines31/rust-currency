//! The `currency` command line tool. See `currency --help`.

mod cli;

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let o = cli::run(&argv);
    if !o.out.is_empty() {
        let mut stdout = std::io::stdout().lock();
        if stdout
            .write_all(o.out.as_bytes())
            .and_then(|()| stdout.flush())
            .is_err()
        {
            return ExitCode::from(1);
        }
    }
    if !o.err.is_empty() {
        let _ = writeln!(
            std::io::stderr(),
            "{}",
            o.err.trim_matches(|c: char| c.is_ascii_whitespace())
        );
    }
    ExitCode::from(o.status)
}
