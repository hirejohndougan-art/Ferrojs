//! Test262 front matter through the runner's metadata parser (side task).
//!
//! The parser reads outside input: every file of the Test262 checkout,
//! and a mis-read `flags` or `negative` silently changes what a test
//! checks, so the conformance numbers would lie. Two modes, picked by the
//! first byte:
//!
//! - **Raw text.** Any UTF-8 source. Parsing must not panic, must give the
//!   same answer twice, must ignore a comment line in front of the source,
//!   and once the block is found, nothing after its closing `---*/` may
//!   change the answer. Accepted metadata must give at least one run mode.
//! - **Model.** A random `Metadata` (includes, features, flags, an
//!   optional `negative`) is written out as front matter in one of many
//!   YAML spellings: flow or block lists, plain, single- or double-quoted
//!   scalars (with `\x`/`\u` escapes), keys in any order, unknown keys,
//!   folded or literal descriptions, comments, CRLF line ends, text before
//!   and after the block. The parser must give back exactly that
//!   `Metadata`. Some inputs also get one planted mistake (an unknown flag,
//!   a bad phase, a missing or non-string type, a list that isn't one, a
//!   number in a list), which must be rejected as invalid metadata.
#![no_main]

use arbitrary::{Result as ArbResult, Unstructured};
use ferrojs_test262::job;
use ferrojs_test262::metadata::{self, Metadata, MetadataError, Negative, Phase};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let [mode, rest @ ..] = data else {
        return;
    };
    if mode & 1 == 0 {
        raw(rest);
    } else {
        let _ = model(&mut Unstructured::new(rest));
    }
});

fn raw(bytes: &[u8]) {
    let Ok(source) = std::str::from_utf8(bytes) else {
        return;
    };
    let first = metadata::parse(source);
    assert_eq!(first, metadata::parse(source), "parsing is deterministic");
    // A line that can't join with the source to make a marker.
    let prefixed = format!("// header\n{source}");
    assert_eq!(
        first,
        metadata::parse(&prefixed),
        "leading comment changed it"
    );
    match &first {
        Err(MetadataError::Missing) => assert!(!source.contains("/*---")),
        Err(MetadataError::Unterminated) => {}
        // The block was found: text after it can't matter.
        _ => {
            let suffixed = format!("{source}\n---*/ /*--- flags: [bogus]\n");
            assert_eq!(
                first,
                metadata::parse(&suffixed),
                "trailing text changed it"
            );
        }
    }
    if let Ok(meta) = &first {
        assert!(!job::modes(meta).is_empty(), "accepted metadata has no run");
    }
}

/// Flag names the parser knows, with the field each one sets (`None`:
/// `generated`, which is accepted and ignored).
const FLAGS: [&str; 9] = [
    "onlyStrict",
    "noStrict",
    "module",
    "raw",
    "async",
    "CanBlockIsFalse",
    "CanBlockIsTrue",
    "non-deterministic",
    "generated",
];

fn set_flag(meta: &mut Metadata, i: usize) {
    let f = &mut meta.flags;
    match i {
        0 => f.only_strict = true,
        1 => f.no_strict = true,
        2 => f.module = true,
        3 => f.raw = true,
        4 => f.is_async = true,
        5 => f.can_block_is_false = true,
        6 => f.can_block_is_true = true,
        7 => f.non_deterministic = true,
        _ => {}
    }
}

/// Real-looking names, so the corpus starts from shapes Test262 uses.
const NAMES: [&str; 10] = [
    "compareArray.js",
    "propertyHelper.js",
    "asyncHelpers.js",
    "Symbol",
    "Symbol.iterator",
    "Array.prototype.at",
    "class-fields-public",
    "Temporal",
    "BigInt",
    "doneprintHandle.js",
];

/// Error type names, including ones that look like other YAML types
/// once quoted.
const TYPES: [&str; 6] = [
    "SyntaxError",
    "TypeError",
    "ReferenceError",
    "Test262Error",
    "true",
    "123",
];

/// Characters a plain (unquoted) scalar may use anywhere in this target.
const PLAIN: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._-/";
/// Extra characters that force quoting.
const QUOTED_ONLY: &[u8] = b" :#,[]{}'\"\\&*!|>%@`";

/// A list or scalar name: either a real one or a generated one.
fn name(u: &mut Unstructured) -> ArbResult<String> {
    if u.ratio(1, 2)? {
        return Ok((*u.choose(&NAMES)?).to_owned());
    }
    let len = u.int_in_range(1..=12)?;
    let mut s = String::new();
    for i in 0..len {
        let c = if i > 0 && u.ratio(1, 6)? {
            *u.choose(QUOTED_ONLY)?
        } else {
            *u.choose(PLAIN)?
        };
        s.push(char::from(c));
    }
    if u.ratio(1, 16)? {
        s.push(*u.choose(&['é', 'λ', '中', '😀'])?);
    }
    Ok(s)
}

/// Whether `s` reads back as the same string when written plain.
fn plain_ok(s: &str) -> bool {
    let Some(first) = s.bytes().next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() || !s.bytes().all(|b| PLAIN.contains(&b)) {
        return false;
    }
    // Plain scalars YAML resolves to something other than a string.
    let lower = s.to_ascii_lowercase();
    !matches!(lower.as_str(), "true" | "false" | "null")
}

/// Writes `s` as a YAML scalar in a style that reads back as `s`.
fn scalar(u: &mut Unstructured, s: &str) -> ArbResult<String> {
    let style = u.int_in_range(0..=2)?;
    if style == 0 && plain_ok(s) {
        return Ok(s.to_owned());
    }
    if style == 1 {
        return Ok(format!("'{}'", s.replace('\'', "''")));
    }
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_ascii() && u.ratio(1, 8)? => out.push_str(&format!("\\x{:02x}", c as u32)),
            c if (c as u32) < 0x10000 && u.ratio(1, 8)? => {
                out.push_str(&format!("\\u{:04X}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    Ok(out)
}

/// Writes a list value after `key:`, flow or block style. Each item is
/// already a YAML scalar.
fn list(u: &mut Unstructured, key: &str, items: &[String], nl: &str) -> ArbResult<String> {
    if items.is_empty() {
        return Ok(match u.int_in_range(0..=2)? {
            0 => format!("{key}: []{nl}"),
            1 => format!("{key}:{nl}"),
            _ => String::new(),
        });
    }
    if u.ratio(1, 2)? {
        let sep = if u.ratio(1, 2)? { ", " } else { "," };
        Ok(format!("{key}: [{}]{nl}", items.join(sep)))
    } else {
        let indent = if u.ratio(1, 2)? { "  " } else { "" };
        let mut s = format!("{key}:{nl}");
        for item in items {
            s.push_str(&format!("{indent}- {item}{nl}"));
            if u.ratio(1, 10)? {
                s.push_str(&format!("{indent}# comment{nl}"));
            }
        }
        Ok(s)
    }
}

/// Free text for headers, descriptions and bodies, never containing the
/// closing marker.
fn text(u: &mut Unstructured, max: usize) -> ArbResult<String> {
    const WORDS: [&str; 10] = [
        "a",
        "test",
        "---",
        "/*",
        "*/",
        "#",
        "key: value",
        "- item",
        "[x]",
        "'q'",
    ];
    let n = u.int_in_range(0..=max)?;
    let mut s = String::new();
    for _ in 0..n {
        s.push_str(u.choose(&WORDS)?);
        s.push(' ');
    }
    Ok(s.replace("---*/", "--- */"))
}

/// The planted mistake, if any.
#[derive(Clone, Copy, PartialEq)]
enum Mistake {
    None,
    UnknownFlag,
    BadPhase,
    MissingType,
    TypeNotString,
    ScalarList,
    NumberInList,
}

fn model(u: &mut Unstructured) -> ArbResult<()> {
    let nl = if u.ratio(1, 8)? { "\r\n" } else { "\n" };
    let mut want = Metadata::default();
    let mistake = if u.ratio(1, 4)? {
        *u.choose(&[
            Mistake::UnknownFlag,
            Mistake::BadPhase,
            Mistake::MissingType,
            Mistake::TypeNotString,
            Mistake::ScalarList,
            Mistake::NumberInList,
        ])?
    } else {
        Mistake::None
    };

    // Each entry is one top-level key's lines; shuffled before writing.
    let mut entries: Vec<String> = Vec::new();

    for key in ["includes", "features"] {
        let n = u.int_in_range(0..=5)?;
        let mut items = Vec::new();
        for _ in 0..n {
            let s = name(u)?;
            items.push(scalar(u, &s)?);
            if key == "includes" {
                want.includes.push(s);
            } else {
                want.features.push(s);
            }
        }
        if mistake == Mistake::NumberInList && key == "features" {
            items.push("5".to_owned());
        }
        if mistake == Mistake::ScalarList && key == "includes" {
            entries.push(format!("includes: {}{nl}", scalar(u, "compareArray.js")?));
        } else {
            entries.push(list(u, key, &items, nl)?);
        }
    }

    let mut flags = Vec::new();
    for _ in 0..u.int_in_range(0..=4)? {
        let i = u.choose_index(FLAGS.len())?;
        set_flag(&mut want, i);
        flags.push(scalar(u, FLAGS[i])?);
    }
    if mistake == Mistake::UnknownFlag {
        let bogus = *u.choose(&["strict", "OnlyStrict", "modules", "", "generated "])?;
        let at = u.int_in_range(0..=flags.len())?;
        let written = if bogus.is_empty() {
            "''".to_owned()
        } else {
            format!("'{bogus}'")
        };
        flags.insert(at, written);
    }
    entries.push(list(u, "flags", &flags, nl)?);

    let bad_negative = matches!(
        mistake,
        Mistake::BadPhase | Mistake::MissingType | Mistake::TypeNotString
    );
    if bad_negative || u.ratio(1, 3)? {
        let phase = *u.choose(&[Phase::Parse, Phase::Resolution, Phase::Runtime])?;
        let error_type = (*u.choose(&TYPES)?).to_owned();
        let phase_text = match (mistake, phase) {
            (Mistake::BadPhase, _) => (*u.choose(&["later", "Parse", "early", "[parse]"])?).into(),
            (_, Phase::Parse) => scalar(u, "parse")?,
            (_, Phase::Resolution) => scalar(u, "resolution")?,
            (_, Phase::Runtime) => scalar(u, "runtime")?,
        };
        let type_text = match mistake {
            Mistake::TypeNotString => (*u.choose(&["[SyntaxError]", "7", "{a: b}", "~"])?).into(),
            // Plain `true` and `123` aren't strings: quote those.
            _ if !plain_ok(&error_type) => format!("'{error_type}'"),
            _ => scalar(u, &error_type)?,
        };
        let mut fields = vec![format!("phase: {phase_text}")];
        if mistake != Mistake::MissingType {
            fields.push(format!("type: {type_text}"));
        }
        if u.ratio(1, 2)? {
            fields.reverse();
        }
        if u.ratio(1, 3)? {
            entries.push(format!("negative: {{{}}}{nl}", fields.join(", ")));
        } else {
            let mut s = format!("negative:{nl}");
            for f in &fields {
                s.push_str(&format!("  {f}{nl}"));
            }
            entries.push(s);
        }
        want.negative = Some(Negative { phase, error_type });
    }

    // Keys the parser ignores.
    if u.ratio(1, 2)? {
        entries.push(format!(
            "esid: {}{nl}",
            scalar(u, "sec-array.prototype.at")?
        ));
    }
    if u.ratio(1, 2)? {
        let style = *u.choose(&[">", "|", ">-", "|+"])?;
        let mut s = format!("description: {style}{nl}");
        for _ in 0..u.int_in_range(1..=3)? {
            s.push_str(&format!("  {}{nl}", text(u, 6)?));
        }
        entries.push(s);
    }
    if u.ratio(1, 4)? {
        entries.push(format!("info: |{nl}  {}{nl}", text(u, 6)?));
    }

    // Shuffle the keys.
    for i in (1..entries.len()).rev() {
        let j = u.int_in_range(0..=i)?;
        entries.swap(i, j);
    }

    let header = text(u, 5)?.replace("/*---", "/* ---");
    let body = text(u, 8)?;
    let mut source = format!("// {header}{nl}/*---{nl}");
    for e in &entries {
        source.push_str(e);
        if u.ratio(1, 10)? {
            source.push_str(&format!("# a comment{nl}"));
        }
    }
    source.push_str(&format!("---*/{nl}{body}{nl}"));

    let got = metadata::parse(&source);
    if mistake == Mistake::None {
        assert_eq!(got, Ok(want), "source:\n{source}");
    } else {
        assert!(
            matches!(got, Err(MetadataError::Invalid(_))),
            "planted mistake not rejected: {got:?}\nsource:\n{source}"
        );
    }
    Ok(())
}
