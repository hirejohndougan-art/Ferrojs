//! The `ferrojs` command (task 1.9): runs a script and prints uncaught
//! errors.
//!
//! ```text
//! ferrojs <file.js>        run a script file
//! ferrojs -e '<source>'    run source text
//! ferrojs -- <file.js>     a file whose name starts with `-`
//! ```
//!
//! Any of these can start with `--heap-size <size>`: the heap limit in
//! bytes, or with a `K`, `M` or `G` suffix (binary units), at most `4G`.
//! The default is 1 GiB. Memory is committed only as the
//! heap fills, so the limit costs nothing until a script needs it.
//!
//! Scripts get one host function, `print(value)`, which writes
//! `String(value)` and a newline to standard output (the convention of the
//! Test262 and differential-test hosts). An uncaught error goes to
//! standard error; the exit status is 0 on success, 1 for an uncaught
//! error or a syntax error, 2 for usage errors and unreadable files, and 3
//! for scripts FerroJS can't run yet.

use std::io::Write;
use std::process::ExitCode;

use ferrojs::{Engine, Error, JsValue, Options, DEFAULT_HEAP_SIZE, MAX_HEAP_SIZE};

const USAGE: &str = "usage: ferrojs [--heap-size <size>] <file.js>\n       \
                     ferrojs [--heap-size <size>] -e '<source>'";

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

/// A `--heap-size` value: bytes, or a number with a `K`, `M` or `G` suffix
/// (powers of 1024, either case). `None` if it isn't one or is over 4 GiB.
fn parse_size(text: &str) -> Option<u64> {
    let (digits, unit) = match text.char_indices().last()? {
        (i, 'k' | 'K') => (&text[..i], 1 << 10),
        (i, 'm' | 'M') => (&text[..i], 1 << 20),
        (i, 'g' | 'G') => (&text[..i], 1 << 30),
        _ => (text, 1),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let size = digits.parse::<u64>().ok()?.checked_mul(unit)?;
    (size <= MAX_HEAP_SIZE).then_some(size)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut heap_size = DEFAULT_HEAP_SIZE;
    if args.first().is_some_and(|a| a == "--heap-size") {
        let Some(size) = args.get(1).and_then(|s| parse_size(s)) else {
            eprintln!("ferrojs: --heap-size needs a size such as 64M or 1G, at most 4G");
            return ExitCode::from(2);
        };
        heap_size = size;
        args.drain(..2);
    }
    let (name, source) = match args.as_slice() {
        [flag, source] if flag == "-e" => ("<command line>".to_owned(), Some(source.clone())),
        [flag] if flag == "-h" || flag == "--help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [path] if !path.starts_with('-') => read(path),
        [dashes, path] if dashes == "--" => read(path),
        _ => return usage(),
    };
    let (name, source) = match (name, source) {
        (name, Some(source)) => (name, source),
        (_, None) => return ExitCode::from(2),
    };
    run(&name, &source, heap_size)
}

/// The file at `path` (name and text), or `None` after reporting why not.
fn read(path: &str) -> (String, Option<String>) {
    match std::fs::read_to_string(path) {
        Ok(s) => (path.to_owned(), Some(s)),
        Err(e) => {
            eprintln!("ferrojs: can't read {path}: {e}");
            (path.to_owned(), None)
        }
    }
}

fn run(name: &str, source: &str, heap_size: u64) -> ExitCode {
    let options = Options {
        heap_size,
        ..Options::default()
    };
    let mut engine = match Engine::with_options(options) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("ferrojs: {e}");
            return ExitCode::from(2);
        }
    };
    let installed = engine.register("print", |args| {
        let line = args.first().map_or_else(String::new, JsValue::to_string);
        let mut out = std::io::stdout().lock();
        // A closed pipe isn't the script's fault: ignore write errors.
        let _ = writeln!(out, "{line}");
        Ok(JsValue::Undefined)
    });
    if let Err(e) = installed {
        eprintln!("ferrojs: {e}");
        return ExitCode::from(2);
    }
    let result = engine.run(source);
    let _ = std::io::stdout().flush();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e @ Error::Unsupported(_)) => {
            eprintln!("{name}: {e}");
            ExitCode::from(3)
        }
        Err(e) => {
            eprintln!("{name}: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_size;

    #[test]
    fn heap_sizes_parse_with_binary_units() {
        assert_eq!(parse_size("1048576"), Some(1 << 20));
        assert_eq!(parse_size("512k"), Some(512 << 10));
        assert_eq!(parse_size("64M"), Some(64 << 20));
        assert_eq!(parse_size("1g"), Some(1 << 30));
        assert_eq!(parse_size("4G"), Some(4 << 30));
        for bad in [
            "",
            "M",
            "5G",
            "4097M",
            "-1M",
            "1.5G",
            "64MB",
            " 64M",
            "99999999999999999999",
        ] {
            assert_eq!(parse_size(bad), None, "{bad:?}");
        }
    }
}
