//! `toLowerCase` and `toUpperCase` (and their locale forms, which FerroJS
//! maps the same way) checked against an independent implementation:
//! Rust's `str::to_lowercase` and `str::to_uppercase`, which apply the
//! same full Unicode case mappings and the same Final_Sigma rule of
//! SpecialCasing, from the standard library's own Case_Ignorable and Cased
//! tables. FerroJS takes the mappings from the standard library too, but
//! Final_Sigma from its own Case_Ignorable table and a Cased test built
//! from `is_lowercase`, `is_uppercase` and the mappings (1.13e, D-076), so
//! these tests catch that table or that test drifting from the mappings'
//! Unicode version. Side task `side-case-oracle`.
//!
//! Every Unicode scalar value is tried in the three places Final_Sigma
//! looks, separated by spaces (neither cased nor case-ignorable, so each
//! context is checked on its own):
//!
//! - `c Σ`: the Σ is final exactly when `c` is cased (or `c` is
//!   case-ignorable and the space before it decides: not final);
//! - `A c Σ`: final when `c` is case-ignorable or cased;
//! - `A Σ c`: final unless `c` is cased and not case-ignorable.

use ferrojs::{Engine, JsValue, Options};

/// Every scalar value from `lo` up to (not including) `hi`.
fn scalars(lo: u32, hi: u32) -> impl Iterator<Item = char> {
    (lo..hi).filter_map(char::from_u32)
}

/// The test string for code points `lo..hi`, built the same way the
/// script below builds it.
fn contexts(lo: u32, hi: u32) -> String {
    let mut s = String::new();
    for c in scalars(lo, hi) {
        s.push(c);
        s.push_str("\u{3A3} A");
        s.push(c);
        s.push_str("\u{3A3} A\u{3A3}");
        s.push(c);
        s.push(' ');
    }
    s
}

/// Runs the four case methods over the context string for `lo..hi` and
/// returns the results, in the order lower, upper, locale lower, locale
/// upper. The string is built in the script, with `fromCodePoint`, so
/// the script stays small.
fn engine_results(engine: &mut Engine, lo: u32, hi: u32) -> [String; 4] {
    engine
        .run(&format!(
            "var s = ''; \
             for (var c = {lo}; c < {hi}; c++) {{ \
               if (c >= 0xD800 && c < 0xE000) continue; \
               var x = String.fromCodePoint(c); \
               s += x + '\\u03A3 A' + x + '\\u03A3 A\\u03A3' + x + ' '; \
             }} \
             var lower = s.toLowerCase(), upper = s.toUpperCase(); \
             var llower = s.toLocaleLowerCase(), lupper = s.toLocaleUpperCase();"
        ))
        .unwrap();
    ["lower", "upper", "llower", "lupper"].map(|name| match engine.global(name) {
        Some(JsValue::String(s)) => s,
        other => panic!("{name} is {other:?}"),
    })
}

/// The first place `got` and `want` differ, with the context around it,
/// so a failure names the code point instead of dumping megabytes.
fn first_difference(got: &str, want: &str) -> String {
    let g: Vec<char> = got.chars().collect();
    let w: Vec<char> = want.chars().collect();
    let at = g.iter().zip(&w).take_while(|(a, b)| a == b).count();
    let window = |v: &[char]| {
        let start = at.saturating_sub(12);
        let end = (at + 12).min(v.len());
        v[start..end]
            .iter()
            .map(|c| format!("{:04X}", u32::from(*c)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "first difference at char {at} (lengths {} and {})\n got: {}\nwant: {}",
        g.len(),
        w.len(),
        window(&g),
        window(&w)
    )
}

fn check_range(engine: &mut Engine, lo: u32, hi: u32) {
    let s = contexts(lo, hi);
    let want_lower = s.to_lowercase();
    let want_upper = s.to_uppercase();
    let [lower, upper, llower, lupper] = engine_results(engine, lo, hi);
    for (name, got, want) in [
        ("toLowerCase", &lower, &want_lower),
        ("toUpperCase", &upper, &want_upper),
        ("toLocaleLowerCase", &llower, &want_lower),
        ("toLocaleUpperCase", &lupper, &want_upper),
    ] {
        assert!(
            got == want,
            "{name} over U+{lo:04X}..U+{hi:04X}: {}",
            first_difference(got, want)
        );
    }
}

#[test]
fn every_code_point_in_every_final_sigma_context_matches_rust() {
    // One engine per chunk of the code space, so a failure points at a
    // range and no single string gets large.
    let mut lo = 0;
    while lo < 0x11_0000 {
        let hi = (lo + 0x2000).min(0x11_0000);
        let mut engine = Engine::new().unwrap();
        check_range(&mut engine, lo, hi);
        lo = hi;
    }
}

#[test]
fn final_sigma_sequences_match_rust() {
    // Longer runs of case-ignorables on both sides, astral cased and
    // case-ignorable code points (surrogate pairs on the JS side), a
    // titlecase letter, a Σ at both ends and runs of Σ.
    let cases = [
        "\u{3A3}",
        "A\u{3A3}",
        "\u{3A3}A",
        "A\u{3A3}\u{3A3}",
        "A\u{3A3}\u{3A3}\u{3A3} \u{3A3}\u{3A3}",
        "A.\u{AD}'\u{301}\u{3A3}",
        "A\u{3A3}.\u{AD}'\u{301}",
        "A\u{3A3}.\u{AD}'\u{301}b",
        "A\u{3A3}.\u{AD}'\u{301}1",
        "\u{1C5}\u{3A3}",
        "\u{10400}\u{3A3}",
        "\u{10400}\u{1D167}\u{3A3}",
        "A\u{3A3}\u{1D167}\u{10428}",
        "A\u{3A3}\u{E0001}",
        "\u{3A3}\u{301}A\u{301}\u{3A3}\u{301}",
        "\u{39F}\u{3A3}\u{39F}\u{3A3} \u{391}\u{3A3}. \u{3A3}\u{391}",
        "A\u{345}\u{3A3}",
        "A\u{3A3}\u{345}",
        "A\u{3A3}\u{345}b",
        "\u{130}\u{3A3}\u{307}",
        "\u{DF}\u{FB01}\u{149}\u{1F0}\u{390}\u{3A3}",
        // U+0558 is cased and, after Unicode 16.0, case-ignorable too; the
        // Unicode 16.0 table missed that (found by the test above).
        "\u{558}\u{3A3}",
        "A\u{3A3}\u{558}",
        "A\u{558}\u{3A3}\u{558}",
    ];
    let mut engine = Engine::with_options(Options {
        gc_stress: true,
        ..Options::default()
    })
    .unwrap();
    for case in cases {
        let literal: String = case.encode_utf16().map(|u| format!("\\u{u:04X}")).collect();
        engine
            .run(&format!(
                "var s = '{literal}'; \
                 var lower = s.toLowerCase(), upper = s.toUpperCase(); \
                 var wrapped = new String(s).toLowerCase(); \
                 var rope = (s.slice(0, 1) + s.slice(1)).toLowerCase();"
            ))
            .unwrap();
        let get = |name: &str| match engine.global(name) {
            Some(JsValue::String(s)) => s,
            other => panic!("{name} is {other:?}"),
        };
        let want = case.to_lowercase();
        assert_eq!(get("lower"), want, "toLowerCase of {case:?}");
        assert_eq!(get("wrapped"), want, "toLowerCase of new String({case:?})");
        assert_eq!(get("rope"), want, "toLowerCase of a rope of {case:?}");
        assert_eq!(get("upper"), case.to_uppercase(), "toUpperCase of {case:?}");
    }
}

#[test]
fn lone_surrogates_stay_and_end_a_final_sigma_scan() {
    // A lone surrogate is neither cased nor case-ignorable, so it acts
    // like the start or end of the string for Final_Sigma; it maps to
    // itself. Read back as code units, since a host string can't hold one.
    let mut engine = Engine::new().unwrap();
    engine
        .run(
            "function units(s) { var o = []; \
               for (var i = 0; i < s.length; i++) o.push(s.charCodeAt(i).toString(16)); \
               return o.join(' '); } \
             var S = String.fromCharCode; \
             var a = units(('A\\u03A3' + S(0xD800)).toLowerCase()); \
             var b = units((S(0xDC00) + '\\u03A3a').toLowerCase()); \
             var c = units(('A' + S(0xDFFF) + '\\u03A3').toLowerCase()); \
             var d = units(('A\\u03A3\\u0301' + S(0xD83D)).toLowerCase()); \
             var e = units((S(0xD800) + '\\u00DFx' + S(0xDC00)).toUpperCase());",
        )
        .unwrap();
    let get = |name: &str| match engine.global(name) {
        Some(JsValue::String(s)) => s,
        other => panic!("{name} is {other:?}"),
    };
    // Final: cased A before, a non-ignorable, non-cased unit after.
    assert_eq!(get("a"), "61 3c2 d800");
    // Not final: nothing cased before (the lone surrogate stops the scan).
    assert_eq!(get("b"), "dc00 3c3 61");
    assert_eq!(get("c"), "61 dfff 3c3");
    // Final: the combining mark is skipped, then the surrogate stops it.
    assert_eq!(get("d"), "61 3c2 301 d83d");
    assert_eq!(get("e"), "d800 53 53 58 dc00");
}
