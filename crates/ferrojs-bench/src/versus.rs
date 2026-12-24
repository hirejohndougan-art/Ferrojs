//! Wall-clock comparison of the `ferrojs` command with another engine,
//! normally QuickJS (task 1.15, D-115).
//!
//! The scripts live in `crates/ferrojs-bench/scripts/`. Each one prints a
//! single checksum line and declares, in its leading comment block:
//!
//! ```text
//! // expect: <what the full-size run prints>
//! // small: <BENCH_SIZE> => <what a run with that size prints>
//! ```
//!
//! The expected values come from Node.js. The `vsqjs` tool runs every
//! script at full size on both engines, rejects a run whose output differs
//! from `expect`, and reports the median wall time and the ratio
//! FerroJS / reference per script, plus the geometric mean over every
//! script but `startup` (which is reported on its own). The unit tests of
//! this crate run each script at its `small` size through the embedding
//! API, so the scripts can't silently stop working on FerroJS.
//!
//! This module holds the parts with no process handling, so they can be
//! tested: header parsing, statistics and the report.

use std::fmt::Write as _;
use std::time::Duration;

/// The expectations a benchmark script declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// What the full-size run prints (one line).
    pub expect: String,
    /// The `BENCH_SIZE` for the quick check.
    pub small_size: u64,
    /// What the quick check prints.
    pub small_expect: String,
}

/// Reads the `expect` and `small` lines from the leading `//` comments.
pub fn parse_header(source: &str) -> Result<Header, String> {
    let mut expect = None;
    let mut small = None;
    for line in source.lines() {
        let Some(comment) = line.strip_prefix("//") else {
            break;
        };
        let comment = comment.trim();
        if let Some(v) = comment.strip_prefix("expect:") {
            expect = Some(v.trim().to_owned());
        } else if let Some(v) = comment.strip_prefix("small:") {
            let (size, out) = v
                .split_once("=>")
                .ok_or_else(|| format!("`small:` line needs `<size> => <output>`: {line}"))?;
            let size = size
                .trim()
                .parse::<u64>()
                .map_err(|e| format!("bad size in `{line}`: {e}"))?;
            small = Some((size, out.trim().to_owned()));
        }
    }
    let expect = expect.ok_or("no `// expect:` line in the leading comments")?;
    let (small_size, small_expect) = small.ok_or("no `// small:` line in the leading comments")?;
    Ok(Header {
        expect,
        small_size,
        small_expect,
    })
}

/// The median of `samples` (the mean of the middle two for an even count).
/// Panics on an empty slice.
pub fn median(samples: &[Duration]) -> Duration {
    assert!(!samples.is_empty(), "median of no samples");
    let mut s = samples.to_vec();
    s.sort();
    let mid = s.len() / 2;
    if s.len() % 2 == 1 {
        s[mid]
    } else {
        (s[mid - 1] + s[mid]) / 2
    }
}

/// The geometric mean of positive ratios; `None` for an empty list.
pub fn geomean(ratios: &[f64]) -> Option<f64> {
    if ratios.is_empty() {
        return None;
    }
    let log_sum: f64 = ratios.iter().map(|r| r.ln()).sum();
    Some((log_sum / ratios.len() as f64).exp())
}

/// One script's result.
#[derive(Debug, Clone)]
pub struct Row {
    /// Script name without `.js`.
    pub name: String,
    /// Median wall time on FerroJS.
    pub ferrojs: Duration,
    /// Median wall time on the reference engine.
    pub reference: Duration,
}

impl Row {
    /// FerroJS time divided by the reference time (above 1: FerroJS is slower).
    pub fn ratio(&self) -> f64 {
        self.ferrojs.as_secs_f64() / self.reference.as_secs_f64().max(1e-9)
    }
}

/// The name of the script measured on its own, outside the geometric mean.
pub const STARTUP: &str = "startup";

/// The geometric mean ratio of every row but [`STARTUP`].
pub fn summary_ratio(rows: &[Row]) -> Option<f64> {
    let r: Vec<f64> = rows
        .iter()
        .filter(|r| r.name != STARTUP)
        .map(Row::ratio)
        .collect();
    geomean(&r)
}

/// A Markdown report: one table row per script, slowest ratio first, then
/// the summary line.
pub fn report(rows: &[Row], reference: &str, runs: usize) -> String {
    let mut sorted: Vec<&Row> = rows.iter().collect();
    sorted.sort_by(|a, b| b.ratio().total_cmp(&a.ratio()).then(a.name.cmp(&b.name)));
    let mut out = String::new();
    let _ = writeln!(
        out,
        "| Script | FerroJS (ms) | {reference} (ms) | Ratio |\n| --- | ---: | ---: | ---: |"
    );
    for r in sorted {
        let _ = writeln!(
            out,
            "| {} | {:.1} | {:.1} | {:.2}× |",
            r.name,
            r.ferrojs.as_secs_f64() * 1e3,
            r.reference.as_secs_f64() * 1e3,
            r.ratio()
        );
    }
    let _ = writeln!(out);
    match summary_ratio(rows) {
        Some(g) => {
            let _ = writeln!(
                out,
                "Geometric mean ratio (all scripts but `{STARTUP}`, median of {runs} runs): {g:.2}×"
            );
        }
        None => {
            let _ = writeln!(out, "No scripts besides `{STARTUP}` were measured.");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn header_is_read_from_leading_comments() {
        let h = parse_header(
            "// What it does.\n//\n// expect: 1:2\n// small: 10 => 3:4\nprint(1);\n// expect: no\n",
        )
        .unwrap();
        assert_eq!(
            h,
            Header {
                expect: "1:2".into(),
                small_size: 10,
                small_expect: "3:4".into()
            }
        );
    }

    #[test]
    fn header_lines_after_code_are_ignored() {
        assert!(parse_header("// small: 1 => 1\nprint(1);\n// expect: 1\n").is_err());
    }

    #[test]
    fn header_errors() {
        assert!(parse_header("// expect: 1\n").is_err());
        assert!(parse_header("// small: 2 => 2\n").is_err());
        assert!(parse_header("// expect: 1\n// small: x => 2\n").is_err());
        assert!(parse_header("// expect: 1\n// small: 2\n").is_err());
    }

    #[test]
    fn median_odd_and_even() {
        assert_eq!(median(&[ms(5), ms(1), ms(3)]), ms(3));
        assert_eq!(median(&[ms(4), ms(1), ms(2), ms(10)]), ms(3));
        assert_eq!(median(&[ms(7)]), ms(7));
    }

    #[test]
    #[should_panic(expected = "median of no samples")]
    fn median_of_nothing_panics() {
        median(&[]);
    }

    #[test]
    fn geomean_values() {
        assert_eq!(geomean(&[]), None);
        assert!((geomean(&[2.0, 8.0]).unwrap() - 4.0).abs() < 1e-12);
        assert!((geomean(&[3.0]).unwrap() - 3.0).abs() < 1e-12);
    }

    #[test]
    fn summary_leaves_out_startup() {
        let rows = [
            Row {
                name: "a".into(),
                ferrojs: ms(200),
                reference: ms(100),
            },
            Row {
                name: "b".into(),
                ferrojs: ms(800),
                reference: ms(100),
            },
            Row {
                name: STARTUP.into(),
                ferrojs: ms(1000),
                reference: ms(1),
            },
        ];
        assert!((summary_ratio(&rows).unwrap() - 4.0).abs() < 1e-9);
        let text = report(&rows, "QuickJS", 5);
        let b = text.find("| b |").unwrap();
        let a = text.find("| a |").unwrap();
        assert!(text.find("| startup |").unwrap() < b && b < a, "{text}");
        assert!(text.contains("| a | 200.0 | 100.0 | 2.00× |"), "{text}");
        assert!(text.contains("median of 5 runs): 4.00×"), "{text}");
    }

    #[test]
    fn report_with_only_startup() {
        let rows = [Row {
            name: STARTUP.into(),
            ferrojs: ms(2),
            reference: ms(1),
        }];
        assert_eq!(summary_ratio(&rows), None);
        assert!(report(&rows, "QuickJS", 1).contains("No scripts besides"));
    }
}
