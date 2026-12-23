# FerroJS interpreter vs QuickJS

Task 1.15, decisions D-115 (method) and D-116 (first result). Re-measure
with `tools/vs-quickjs.sh` (`QJS=/path/to/qjs` to choose the binary) and
add a dated section; keep the old ones.

Wall time includes process start for both engines. Each script runs once
per engine to check its output against the `// expect:` line (computed
with Node.js), then five times alternating; the table shows medians.
The Phase 1 target is within 2× of QuickJS; it is judged on the combined
Phase 1 branch, not on any single task's branch.

## 2026-12-22 — `main` at 073fc6a

Machine: cloud container, 2 cores, Intel Xeon 2.1 GHz, Ubuntu 24.04.
FerroJS: `cargo build --release` (`ferrojs` command).

### Against current QuickJS (github.com/bellard/quickjs at 6daaa0f, 2026-12-16, VERSION 2026-06-04)

| Script | FerroJS (ms) | QuickJS (ms) | Ratio |
| --- | ---: | ---: | ---: |
| trees | 12304.2 | 673.4 | 18.27× |
| objects | 2325.5 | 137.7 | 16.88× |
| nbody | 2779.8 | 213.5 | 13.02× |
| fib | 1224.9 | 106.9 | 11.46× |
| strings | 300.1 | 34.7 | 8.65× |
| closures | 1320.3 | 157.5 | 8.38× |
| sieve | 791.9 | 133.5 | 5.93× |
| bitops | 351.5 | 61.3 | 5.73× |
| loops | 628.0 | 116.9 | 5.37× |
| startup | 5.9 | 1.7 | 3.53× |
| exceptions | 244.0 | 131.3 | 1.86× |

Geometric mean ratio (all scripts but `startup`, median of 5 runs): **8.04×**

### Against Ubuntu's QuickJS package (2021-03-27)

| Script | FerroJS (ms) | QuickJS (ms) | Ratio |
| --- | ---: | ---: | ---: |
| objects | 2420.4 | 174.1 | 13.90× |
| fib | 1222.3 | 89.5 | 13.65× |
| trees | 9600.4 | 867.0 | 11.07× |
| nbody | 2274.0 | 217.8 | 10.44× |
| closures | 1277.0 | 199.6 | 6.40× |
| strings | 307.6 | 50.0 | 6.15× |
| sieve | 762.8 | 130.5 | 5.84× |
| bitops | 335.7 | 62.4 | 5.38× |
| loops | 562.6 | 129.0 | 4.36× |
| startup | 5.1 | 1.4 | 3.51× |
| exceptions | 232.4 | 124.6 | 1.87× |

Geometric mean ratio (all scripts but `startup`, median of 5 runs): **6.83×**

Noise: the same FerroJS binary took 12.3 s and 9.6 s on `trees` in the
two runs (GC-heavy, sensitive to machine load); the other scripts moved
by under 15%.

### Slowest paths (Callgrind, small sizes of fib, objects, trees)

1. Named property get/set and global loads convert the property name to
   UTF-16 units on every access (`Interp::key`, `name_key` →
   `string::units`): about 40% of fib, 30–40% of objects and trees.
2. No inline caches: `shape::lookup` on every access (13% of objects).
3. `object::set` always enters a GC scope with allocation checks, even
   for an existing property (20–25% of objects and trees).
4. Bounds-checked cage reads, `Heap::cell_size`, `Value::kind` (3–6%
   each); malloc/free per call frame (about 10% of fib).

Proposed follow-ups (D-116): interned property keys, monomorphic inline
caches, a fast path for setting an existing property, allocation-free
call frames; re-measure after each.
