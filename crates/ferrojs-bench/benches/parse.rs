//! Front-end benchmark (D-018): parsing, scope analysis and early-error
//! checks for a generated script, the path every script takes before it
//! runs (task 1.5).
//!
//! Plus scaling pairs (task 1.16, D-066: `benchcheck` fails when the `_2n`
//! count is over 2.2 times the `_n` count) for the front end and the
//! bytecode compiler, on the shapes of source that made the compiler
//! quadratic before `hold/side-parse-scaling`: many functions (each one
//! scanned every symbol of the program for its locals) and a deeply nested
//! expression (the side-effect check walked the whole right operand at
//! every level). Statement lists, string literals and object literals are
//! measured too, since they grow the constant pool and the scope tree.
//!
//! Linux-only like the other benchmarks: every item is behind
//! `cfg(target_os = "linux")`, and other platforms get an empty `main`.

#[cfg(target_os = "linux")]
use std::hint::black_box;

#[cfg(target_os = "linux")]
use ferrojs_compiler::{compile_script_source, parse, Goal};
#[cfg(target_os = "linux")]
use gungraun::prelude::*;

/// About 200 lines of ordinary code: functions, closures, classes, loops,
/// object and array literals, templates and destructuring.
#[cfg(target_os = "linux")]
fn mixed_script() -> String {
    let mut s = String::from("'use strict';\n");
    for i in 0..20 {
        s.push_str(&format!(
            "function f{i}(a, b = {i}, ...rest) {{\n\
             \x20 let total = 0;\n\
             \x20 for (let k = 0; k < a.length; k++) {{ total += a[k] * b; }}\n\
             \x20 const {{ x, y: [p, q] }} = {{ x: total, y: [1, 2] }};\n\
             \x20 return `${{x + p + q}}:${{rest.length}}`;\n\
             }}\n\
             class C{i} extends Object {{\n\
             \x20 #v = {i};\n\
             \x20 get v() {{ return this.#v; }}\n\
             \x20 static make() {{ return new C{i}(); }}\n\
             }}\n\
             const g{i} = (n) => n > 1 ? g{i}(n - 1) + n : 1;\n"
        ));
    }
    s
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::mixed(setup = mixed_script)]
fn front_end(source: String) -> bool {
    let allocator = ferrojs_compiler::Allocator::default();
    parse(&allocator, black_box(&source), Goal::Script).is_ok()
}

/// `n` top-level functions, each with a parameter, two locals and a
/// closure (scope analysis, then one compiled function each).
#[cfg(target_os = "linux")]
fn functions(n: usize) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!(
            "function f{i}(a) {{ let b = a + {i}; const g = () => b; return g(); }}\n"
        ));
    }
    s
}

/// One function whose body is `n` `let` statements, each using the one
/// before: register allocation for many locals.
#[cfg(target_os = "linux")]
fn statements(n: usize) -> String {
    let mut s = String::from("function f() {\n let v0 = 0;\n");
    for i in 1..n {
        s.push_str(&format!(" let v{i} = v{} + {i};\n", i - 1));
    }
    s.push_str(&format!(" return v{};\n}}\n", n - 1));
    s
}

/// A local plus an expression nested `n` deep on the right: `a + (1 +
/// (2 + (... + a)))`.
#[cfg(target_os = "linux")]
fn nested(n: usize) -> String {
    let mut s = String::from("function f(a) { return a + ");
    for i in 0..n {
        s.push_str(&format!("({i} + "));
    }
    s.push('a');
    for _ in 0..n {
        s.push(')');
    }
    s.push_str("; }\n");
    s
}

/// `n` distinct string literals and as many property names in one object
/// literal (constant pool and atoms).
#[cfg(target_os = "linux")]
fn literals(n: usize) -> String {
    let mut s = String::from("const o = {\n");
    for i in 0..n {
        s.push_str(&format!(" p{i}: 's{i}',\n"));
    }
    s.push_str("};\n");
    s
}

/// Sizes: N is large enough that the per-item work dominates the fixed
/// cost of a parse or compile. The nested expression stays far from the
/// recursion depth that overflows the parser's stack.
#[cfg(target_os = "linux")]
const FUNCTIONS: usize = 400;
#[cfg(target_os = "linux")]
const STATEMENTS: usize = 1000;
#[cfg(target_os = "linux")]
const NESTED: usize = 300;
#[cfg(target_os = "linux")]
const LITERALS: usize = 1000;

#[cfg(target_os = "linux")]
fn functions_n() -> String {
    functions(FUNCTIONS)
}
#[cfg(target_os = "linux")]
fn functions_2n() -> String {
    functions(2 * FUNCTIONS)
}
#[cfg(target_os = "linux")]
fn statements_n() -> String {
    statements(STATEMENTS)
}
#[cfg(target_os = "linux")]
fn statements_2n() -> String {
    statements(2 * STATEMENTS)
}
#[cfg(target_os = "linux")]
fn nested_n() -> String {
    nested(NESTED)
}
#[cfg(target_os = "linux")]
fn nested_2n() -> String {
    nested(2 * NESTED)
}
#[cfg(target_os = "linux")]
fn literals_n() -> String {
    literals(LITERALS)
}
#[cfg(target_os = "linux")]
fn literals_2n() -> String {
    literals(2 * LITERALS)
}

// Parsing alone, on the scaling sources.
#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::functions_n(setup = functions_n)]
#[bench::functions_2n(setup = functions_2n)]
#[bench::nested_n(setup = nested_n)]
#[bench::nested_2n(setup = nested_2n)]
fn parse_only(source: String) -> bool {
    let allocator = ferrojs_compiler::Allocator::default();
    parse(&allocator, black_box(&source), Goal::Script).is_ok()
}

// Parsing and compiling to bytecode: what `Engine::run` does before the
// script runs.
#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::functions_n(setup = functions_n)]
#[bench::functions_2n(setup = functions_2n)]
#[bench::statements_n(setup = statements_n)]
#[bench::statements_2n(setup = statements_2n)]
#[bench::nested_n(setup = nested_n)]
#[bench::nested_2n(setup = nested_2n)]
#[bench::literals_n(setup = literals_n)]
#[bench::literals_2n(setup = literals_2n)]
fn compile(source: String) -> bool {
    compile_script_source(black_box(&source)).is_ok()
}

#[cfg(target_os = "linux")]
library_benchmark_group!(
    name = parse_group,
    benchmarks = [front_end, parse_only, compile]
);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = parse_group);

#[cfg(not(target_os = "linux"))]
fn main() {}
