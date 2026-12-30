//! `toLowerCase`, `toUpperCase` and their locale forms (§22.1.3.28,
//! §22.1.3.30) on arbitrary strings, checked against an independent
//! implementation: Rust's `str::to_lowercase` and `str::to_uppercase`,
//! which apply the full Unicode mappings and SpecialCasing's Final_Sigma
//! from the standard library's own tables (side task `side-case-oracle`).
//! The `string_methods` target checks only that the receivers agree on
//! the case mappings; this one checks the result.
//!
//! The input is a list of pieces: code points from a table of those that
//! matter to the mappings (Σ and its lowercase forms, cased and
//! case-ignorable code points around it, titlecase letters, code points
//! that grow when mapped, astral cased and case-ignorable ones, code
//! points that became case-ignorable after Unicode 16.0), any scalar
//! value, or a lone surrogate. The string goes to the engine as code
//! units, as a flat string, a rope made by `+` of two slices, or a
//! `String` wrapper, and every method's result comes back as code units.
//!
//! The expected result keeps each lone surrogate and maps the
//! well-formed runs between them with Rust: a lone surrogate is neither
//! cased nor case-ignorable, so for Final_Sigma it acts like the start or
//! end of the string, which is where Rust's scan stops on a run.
//!
//! The engine gets a 4 MiB heap and is reused from one input to the next
//! (the script declares nothing). Running out of heap ends the input; any
//! other failure is a bug.
#![no_main]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use arbitrary::Arbitrary;
use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// Code points that matter to the case mappings.
const TABLE: [u32; 40] = [
    0x3A3,   // Σ
    0x3C3,   // σ
    0x3C2,   // ς
    0x41,    // A
    0x61,    // a
    0x20,    // space: neither cased nor case-ignorable
    0x31,    // 1
    0x2E,    // . (case-ignorable)
    0x27,    // ' (case-ignorable)
    0xAD,    // soft hyphen (case-ignorable)
    0x301,   // combining acute (case-ignorable)
    0x345,   // ypogegrammeni: lowercase and case-ignorable
    0x307,   // combining dot above
    0x130,   // İ: lowers to two code points
    0x131,   // ı
    0xDF,    // ß: uppers to SS
    0x1E9E,  // ẞ
    0xFB01,  // ﬁ
    0x149,   // ŉ
    0x1F0,   // ǰ
    0x390,   // ΐ: uppers to three code points
    0x1C5,   // ǅ: titlecase
    0x1F88,  // ᾈ: titlecase
    0x587,   // և
    0x2126,  // Ω (ohm sign)
    0x212A,  // K (Kelvin sign)
    0x558,   // cased; case-ignorable after Unicode 16.0
    0x1AD0,  // case-ignorable after Unicode 16.0
    0x10EC5, // case-ignorable after Unicode 16.0
    0x10400, // 𐐀: astral uppercase
    0x10428, // 𐐨: astral lowercase
    0x1E900, // 𞤀: astral uppercase
    0x1D167, // astral combining mark (case-ignorable)
    0xE0001, // language tag (case-ignorable)
    0x2B0,   // modifier letter h: lowercase and case-ignorable
    0x1D2C,  // modifier capital A: lowercase and case-ignorable
    0x24B6,  // Ⓐ: uppercase, not a letter
    0x2160,  // Ⅰ: uppercase number
    0xFF21,  // fullwidth A
    0x200D,  // zero width joiner (case-ignorable)
];

#[derive(Arbitrary, Debug)]
enum Piece {
    Table(u8),
    Scalar(u32),
    Lone(u16),
}

#[derive(Arbitrary, Debug)]
struct Input {
    pieces: Vec<Piece>,
    /// 0: flat, 1: rope, 2: wrapper.
    receiver: u8,
    /// Where the rope is split.
    split: u8,
}

/// The string's code units.
fn units(pieces: &[Piece]) -> Vec<u16> {
    let mut out = Vec::new();
    let mut buf = [0u16; 2];
    for p in pieces {
        let c = match *p {
            Piece::Table(i) => TABLE[usize::from(i) % TABLE.len()],
            Piece::Scalar(c) => c % 0x11_0000,
            Piece::Lone(u) => {
                out.push(0xD800 + u % 0x800);
                continue;
            }
        };
        match char::from_u32(c) {
            Some(c) => out.extend_from_slice(c.encode_utf16(&mut buf)),
            // A surrogate value: a lone surrogate.
            None => out.push(c as u16),
        }
    }
    out
}

/// The expected mapping: lone surrogates kept, the runs between them
/// mapped by Rust.
fn expected(units: &[u16], upper: bool) -> Vec<u16> {
    fn flush(run: &mut String, out: &mut Vec<u16>, upper: bool) {
        let mapped = if upper {
            run.to_uppercase()
        } else {
            run.to_lowercase()
        };
        out.extend(mapped.encode_utf16());
        run.clear();
    }
    let mut out = Vec::new();
    let mut run = String::new();
    for r in char::decode_utf16(units.iter().copied()) {
        match r {
            Ok(c) => run.push(c),
            Err(e) => {
                flush(&mut run, &mut out, upper);
                out.push(e.unpaired_surrogate());
            }
        }
    }
    flush(&mut run, &mut out, upper);
    out
}

/// How a result comes back: its code units in decimal, each followed by
/// a comma.
fn encode(units: &[u16]) -> String {
    let mut o = String::new();
    for u in units {
        write!(o, "{u},").unwrap();
    }
    o
}

const METHODS: [(&str, bool); 4] = [
    ("toLowerCase", false),
    ("toUpperCase", true),
    ("toLocaleLowerCase", false),
    ("toLocaleUpperCase", true),
];

fn script(units: &[u16], receiver: u8, split: u8) -> String {
    let list = units
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let k = usize::from(split) % (units.len() + 1);
    let receiver = match receiver % 3 {
        0 => "s".to_string(),
        1 => format!("s.slice(0, {k}) + s.slice({k})"),
        _ => "new String(s)".to_string(),
    };
    let mut src = format!(
        "(function () {{\n\
         function u(x) {{ var o = ''; for (var i = 0; i < x.length; i++) o += x.charCodeAt(i) + ','; return o; }}\n\
         var s = String.fromCharCode({list});\n\
         var r = {receiver};\n"
    );
    for (name, _) in METHODS {
        writeln!(src, "out(u(r.{name}()));").unwrap();
    }
    src.push_str("})();\n");
    src
}

type Log = Rc<RefCell<Vec<String>>>;

fn new_engine() -> (Engine, Log) {
    let options = Options {
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 14,
        gc_stress: false,
    };
    let mut engine = Engine::with_options(options).expect("an engine");
    let log: Log = Rc::default();
    let l = log.clone();
    engine
        .register("out", move |args| {
            let Some(JsValue::String(s)) = args.first() else {
                panic!("out() without a string: {args:?}");
            };
            l.borrow_mut().push(s.clone());
            Ok(JsValue::Undefined)
        })
        .expect("out");
    (engine, log)
}

thread_local! {
    /// The engine every input reuses: setting one up is most of the
    /// cost of a short input, and the script leaves nothing behind.
    static SHARED: RefCell<Option<(Engine, Log)>> = const { RefCell::new(None) };
}

fuzz_target!(|input: Input| {
    if input.pieces.len() > 64 {
        return;
    }
    let s = units(&input.pieces);
    let source = script(&s, input.receiver, input.split);
    let (mut engine, log) = SHARED
        .with(|e| e.borrow_mut().take())
        .unwrap_or_else(new_engine);
    log.borrow_mut().clear();
    match engine.run(&source) {
        Ok(()) => {}
        // A full heap ends the input, and the engine with it.
        Err(Error::OutOfMemory) => return,
        Err(e) => panic!("script failed: {e}\n{source}"),
    }
    {
        let got = log.borrow();
        assert_eq!(got.len(), METHODS.len(), "{source}");
        for ((name, upper), got) in METHODS.iter().zip(got.iter()) {
            let want = encode(&expected(&s, *upper));
            assert_eq!(*got, want, "{name} of {s:04X?}\n{source}");
        }
    }
    SHARED.with(|e| *e.borrow_mut() = Some((engine, log)));
});
