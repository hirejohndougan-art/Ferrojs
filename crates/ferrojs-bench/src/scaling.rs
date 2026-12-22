//! The linear-scaling check (task 1.16, D-062, D-066).
//!
//! A scaling workload runs twice, as benchmarks whose ids end in `_n` and
//! `_2n` (size N and 2N). The 2N count must stay under [`MAX_RATIO`] times
//! the N count; a quadratic path gives about 4×. Workloads that are known
//! to be super-linear are listed, with the task that fixes them, in
//! `conformance/scaling-known.txt`; a listed workload that has become
//! linear fails the check too, so the list only ever shrinks (like
//! `tests/diff/pending.txt`, D-065).

use std::collections::BTreeSet;

use crate::baseline::Counts;

/// The largest allowed 2N/N instruction-count ratio.
pub const MAX_RATIO: f64 = 2.2;

const SMALL: &str = "_n";
const LARGE: &str = "_2n";

/// The outcome of the scaling check.
#[derive(Debug, Default)]
pub struct Scaling {
    /// One line per workload, for the report.
    pub report: Vec<String>,
    /// Problems that fail the check.
    pub failures: Vec<String>,
}

impl Scaling {
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Parses the known-super-linear list: one workload id (a benchmark id
/// without its `_n`/`_2n` suffix) per line; `#` starts a comment.
pub fn parse_known(text: &str) -> Result<BTreeSet<String>, String> {
    let mut known = BTreeSet::new();
    for (n, line) in text.lines().enumerate() {
        let id = line.split('#').next().unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        if id.contains(char::is_whitespace) {
            return Err(format!("line {}: expected one workload id", n + 1));
        }
        if !known.insert(id.to_string()) {
            return Err(format!("line {}: duplicate workload {id}", n + 1));
        }
    }
    Ok(known)
}

/// Checks every `_n`/`_2n` pair in `counts`.
pub fn check(counts: &Counts, known: &BTreeSet<String>) -> Scaling {
    let mut s = Scaling::default();
    let mut seen = BTreeSet::new();
    for (id, &small) in counts {
        // `_2n` also ends in `n`, but not in `_n`.
        let Some(workload) = id.strip_suffix(SMALL) else {
            if let Some(workload) = id.strip_suffix(LARGE) {
                if !counts.contains_key(&format!("{workload}{SMALL}")) {
                    s.failures.push(format!("{id} has no {workload}{SMALL}"));
                }
            }
            continue;
        };
        seen.insert(workload.to_string());
        let Some(&large) = counts.get(&format!("{workload}{LARGE}")) else {
            s.failures.push(format!("{id} has no {workload}{LARGE}"));
            continue;
        };
        let ratio = if small == 0 {
            f64::INFINITY
        } else {
            large as f64 / small as f64
        };
        let linear = ratio <= MAX_RATIO;
        let listed = known.contains(workload);
        let tag = match (linear, listed) {
            (true, false) => "linear ",
            (false, true) => "known  ",
            (false, false) => "SUPERLINEAR",
            (true, true) => "NOW LINEAR",
        };
        s.report.push(format!(
            "  {tag} {workload}: {small} -> {large} ({ratio:.2}x)"
        ));
        match (linear, listed) {
            (false, false) => s.failures.push(format!(
                "{workload} grows {ratio:.2}x from N to 2N (limit {MAX_RATIO}x)"
            )),
            (true, true) => s.failures.push(format!(
                "{workload} is linear now ({ratio:.2}x): remove it from the known list"
            )),
            _ => {}
        }
    }
    for id in known.iter().filter(|id| !seen.contains(*id)) {
        s.failures
            .push(format!("{id} is in the known list but didn't run"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(pairs: &[(&str, u64)]) -> Counts {
        pairs.iter().map(|&(k, v)| (k.to_string(), v)).collect()
    }

    fn known(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn linear_passes_quadratic_fails() {
        let c = counts(&[
            ("s/run.a_n", 1000),
            ("s/run.a_2n", 2200),
            ("s/run.b_n", 1000),
            ("s/run.b_2n", 2201),
            ("other/run.x", 5),
        ]);
        let r = check(&c, &known(&[]));
        assert_eq!(r.report.len(), 2);
        assert_eq!(r.failures.len(), 1);
        assert!(r.failures[0].starts_with("s/run.b "), "{:?}", r.failures);
    }

    #[test]
    fn known_list_only_shrinks() {
        let c = counts(&[
            ("s/run.a_n", 1000),
            ("s/run.a_2n", 4000),
            ("s/run.b_n", 1000),
            ("s/run.b_2n", 2000),
        ]);
        assert!(check(&c, &known(&["s/run.a"])).passed());
        let r = check(&c, &known(&["s/run.a", "s/run.b"]));
        assert_eq!(r.failures.len(), 1, "b is linear: {:?}", r.failures);
        let r = check(&c, &known(&["s/run.a", "s/run.gone"]));
        assert_eq!(r.failures.len(), 1, "gone didn't run: {:?}", r.failures);
    }

    #[test]
    fn unpaired_and_zero_counts_fail() {
        let r = check(&counts(&[("s/run.a_n", 10)]), &known(&[]));
        assert!(!r.passed());
        let r = check(&counts(&[("s/run.a_2n", 10)]), &known(&[]));
        assert!(!r.passed());
        let r = check(&counts(&[("s/run.a_n", 0), ("s/run.a_2n", 1)]), &known(&[]));
        assert!(!r.passed());
    }

    #[test]
    fn parses_known_list() {
        let k = parse_known("# header\n s/run.a  # task 1.17\n\ns/run.b\n").unwrap();
        assert_eq!(k, known(&["s/run.a", "s/run.b"]));
        assert!(parse_known("a\na\n").is_err());
        assert!(parse_known("a b\n").is_err());
    }
}
