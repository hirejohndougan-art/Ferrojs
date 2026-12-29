//! Instruction-count benchmarks for FerroJS (decision D-015).
//!
//! The benchmarks live in `benches/` and run under Valgrind through
//! gungraun. This library holds the deterministic inputs they share and the
//! code behind the `benchcheck` tool, which compares the counts with the
//! stored baseline in `conformance/bench-baseline.txt` and checks that the
//! scaling workloads grow linearly ([`scaling`]), and the parts of the
//! `vsqjs` wall-clock comparison with QuickJS that need no processes
//! ([`versus`], task 1.15).

pub mod baseline;
pub mod builtins;
pub mod control;
pub mod inputs;
pub mod interp;
pub mod scaling;
pub mod versus;
