//! `Array.prototype.sort` (ECMA-262 §23.1.3.30, task 1.13g, D-082) run
//! through the whole engine and checked against a model written here
//! (side task): the fuzzer picks the values, holes, values inherited from
//! the prototype, the receiver (an array or an array-like object), the
//! comparator, and whether the collector runs before every allocation.
//!
//! What the model checks, from the spec:
//!
//! - SortIndexedProperties (§23.1.3.30.1) skips absent indices (HasProperty,
//!   so an index the prototype has counts as present and its value is
//!   sorted), and steps 7-10 of `sort` write the sorted values to
//!   `0..itemCount` and delete own `itemCount..len`, after which a
//!   prototype value shows through again;
//! - SortCompare (§23.1.3.30.2) puts `undefined` last without calling the
//!   comparator, orders the rest by ToString code units when there is no
//!   comparator (UTF-16 order, so an astral character sorts below U+FFFF),
//!   and otherwise by ToNumber of the comparator's result (a string, an
//!   object with `valueOf`, ±Infinity and `-0` included);
//! - the sort is stable (required since ES2019): equal keys keep their
//!   order, checked through object identities;
//! - a comparator that throws stops the sort before anything is written
//!   back (step 4 is abrupt before steps 7-10), so the receiver is
//!   unchanged; a comparator that isn't callable throws a `TypeError`
//!   before anything is read (step 1);
//! - an inconsistent comparator gives an implementation-defined order, but
//!   still a permutation of the present values, with the deleted tail;
//! - a comparator that writes to the receiver: its writes below `len` are
//!   overwritten or deleted by steps 7-10, writes at `len` or above stay
//!   (and grow an array's `length`).
//!
//! A watchdog stops a run after 2 s; such a run says nothing.
#![no_main]

use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// The running input's interrupt flag and start time.
type Watched = Mutex<Option<(Arc<AtomicBool>, Instant)>>;

/// Set when the watchdog stopped a run: that run's result says nothing.
static FIRED: AtomicBool = AtomicBool::new(false);

fn watchdog() -> &'static Watched {
    static W: OnceLock<Watched> = OnceLock::new();
    W.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(10));
            if let Some((flag, start)) = &*watchdog().lock().unwrap() {
                if start.elapsed() > Duration::from_secs(2) {
                    FIRED.store(true, Ordering::SeqCst);
                    flag.store(true, Ordering::SeqCst);
                }
            }
        });
        Mutex::new(None)
    })
}

/// Strings values are drawn from: code unit order against code point
/// order (an astral character against U+FFFF), digits sorting as text,
/// prefixes, a NUL, the empty string.
const STRINGS: [&str; 14] = [
    "",
    "a",
    "B",
    "b",
    "10",
    "9",
    "-1",
    "05",
    "\u{e9}",
    "\u{ffff}",
    "\u{1f600}",
    "a\u{0}",
    "aa",
    " ",
];

#[derive(Debug, Clone, Copy)]
enum Elem {
    Hole,
    Undefined,
    Int(i8),
    Str(u8),
    /// `{ k, id, toString }`: `k` is the comparator key, `s` picks the
    /// string `toString` returns (so the default order runs script code).
    Obj {
        k: i8,
        s: u8,
    },
}

impl Elem {
    /// Two bytes per element. Small keys come up often, so equal keys
    /// (which is where stability shows) are common.
    fn decode(tag: u8, x: u8) -> Elem {
        match tag % 8 {
            0 => Elem::Hole,
            1 => Elem::Undefined,
            2 => Elem::Int(x as i8),
            3 => Elem::Int((x % 5) as i8 - 2),
            4 | 5 => Elem::Str(x),
            _ => Elem::Obj {
                k: (x % 5) as i8 - 2,
                s: x >> 4,
            },
        }
    }
}

/// A value the prototype holds at some index.
#[derive(Debug, Clone, Copy)]
enum ProtoVal {
    Int(i8),
    Str(u8),
}

#[derive(Debug, Clone)]
enum Cmp {
    /// No comparator: ToString order.
    Default,
    /// `kk(a) - kk(b)`.
    Asc,
    /// `kk(b) - kk(a)`.
    Desc,
    /// `String(kk(a) - kk(b))`: ToNumber of a string.
    AscString,
    /// `{ valueOf() { return kk(a) - kk(b); } }`: ToNumber runs script code
    /// and the comparator allocates.
    AscValueOf,
    /// `(kk(a) - kk(b)) * 1e308`: ±Infinity, and `0 * 1e308`.
    AscHuge,
    /// `-(kk(b) - kk(a))`: `-0` for ties.
    AscNegZero,
    /// Throws on call number `n` (1-based), else like `Asc`.
    ThrowAt(u8),
    /// Not callable: `null`, `{}`, a number, a string.
    NotCallable(u8),
    /// Returns the next entry of the table each call: inconsistent.
    Table(Vec<i8>),
    /// Like `Asc`, and every call stores `'m'` at index `at` of the
    /// receiver.
    Mutate(u8),
}

/// Everything but the elements.
#[derive(Debug)]
struct Input {
    /// Extra length past the last element (all holes).
    tail: u8,
    proto: Vec<(u8, ProtoVal)>,
    cmp: Cmp,
    array_like: bool,
    gc_stress: bool,
}

impl Input {
    /// Decoded by hand so the header stays short (libFuzzer starts with
    /// inputs of a few bytes and lengthens them slowly): byte 0 picks the
    /// comparator, byte 1 is its parameter, byte 2 holds flags and the
    /// tail, byte 3 the number of prototype values. Then two bytes per
    /// prototype value, the comparator's table if it has one, and two
    /// bytes per element for the rest. Missing bytes read as zero, so a
    /// short input is the default sort of a plain array.
    fn decode(data: &[u8]) -> (Input, Vec<Elem>) {
        let mut pos = 0;
        let mut byte = || {
            let b = data.get(pos).copied().unwrap_or(0);
            pos += 1;
            b
        };
        let (tag, param, flags, nproto) = (byte(), byte(), byte(), byte());
        let proto = (0..nproto % 5)
            .map(|_| {
                let (i, x) = (byte(), byte());
                let v = if x & 1 == 0 {
                    ProtoVal::Int((x as i8) >> 1)
                } else {
                    ProtoVal::Str(x >> 1)
                };
                (i, v)
            })
            .collect();
        let cmp = match tag % 11 {
            0 => Cmp::Default,
            1 => Cmp::Asc,
            2 => Cmp::Desc,
            3 => Cmp::AscString,
            4 => Cmp::AscValueOf,
            5 => Cmp::AscHuge,
            6 => Cmp::AscNegZero,
            7 => Cmp::ThrowAt(param),
            8 => Cmp::NotCallable(param),
            9 => Cmp::Table((0..param % 9).map(|_| byte() as i8).collect()),
            _ => Cmp::Mutate(param),
        };
        let rest = data.get(pos..).unwrap_or(&[]);
        // Collecting before every allocation makes a run some 30 times
        // slower, so it is rare (one value in eight of three bits) and
        // short, and needs two elements to say anything.
        let gc_stress = (flags >> 1) & 7 == 7 && rest.len() >= 4;
        let max = if gc_stress { 6 } else { 48 };
        let elems = rest
            .as_chunks::<2>()
            .0
            .iter()
            .take(max)
            .map(|&[tag, x]| Elem::decode(tag, x))
            .collect();
        let input = Input {
            tail: flags >> 4,
            proto,
            cmp,
            array_like: flags & 1 == 1,
            gc_stress,
        };
        (input, elems)
    }
}

/// One value as the model sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum V {
    Undefined,
    Int(i8),
    Str(usize),
    /// An object by identity (its index in `elems`), with its key and its
    /// `toString` string.
    Obj {
        id: usize,
        k: i8,
        s: usize,
    },
    /// The string `'m'` a mutating comparator stores.
    Marker,
}

impl V {
    /// The token the script prints for this value.
    fn token(self) -> String {
        match self {
            V::Undefined => "u".into(),
            V::Int(n) => format!("n{n}"),
            V::Str(i) => format!("s{i}"),
            V::Obj { id, .. } => format!("o{id}"),
            V::Marker => "m".into(),
        }
    }

    /// The comparator's key `kk(x)`.
    fn key(self) -> i32 {
        match self {
            V::Int(n) => i32::from(n),
            V::Str(i) => i as i32,
            V::Obj { k, .. } => i32::from(k),
            V::Undefined | V::Marker => unreachable!("never compared by key"),
        }
    }

    /// ToString, as UTF-16 code units.
    fn text(self) -> Vec<u16> {
        match self {
            V::Int(n) => n.to_string().encode_utf16().collect(),
            V::Str(i) | V::Obj { s: i, .. } => STRINGS[i].encode_utf16().collect(),
            V::Undefined | V::Marker => unreachable!("never compared as text"),
        }
    }
}

/// A JavaScript string literal for `s`, every code unit escaped.
fn js_str(s: &str) -> String {
    let mut out = String::from("'");
    for u in s.encode_utf16() {
        write!(out, "\\u{u:04x}").unwrap();
    }
    out.push('\'');
    out
}

fn js_val(v: V) -> String {
    match v {
        V::Undefined => "undefined".into(),
        V::Int(n) => n.to_string(),
        V::Str(i) => js_str(STRINGS[i]),
        V::Obj { id, k, s } => format!("mk({k}, {id}, {s})"),
        V::Marker => "'m'".into(),
    }
}

fuzz_target!(|data: &[u8]| {
    let (input, elems) = Input::decode(data);
    let gc_stress = input.gc_stress;
    let len = elems.len() + usize::from(input.tail % 8);
    let proto: Vec<(usize, V)> = input
        .proto
        .iter()
        .take(4)
        .map(|&(i, p)| {
            let v = match p {
                ProtoVal::Int(n) => V::Int(n),
                ProtoVal::Str(s) => V::Str(usize::from(s) % STRINGS.len()),
            };
            (usize::from(i) % (len + 2), v)
        })
        .collect();
    // Own values by index.
    let own: Vec<Option<V>> = elems
        .iter()
        .enumerate()
        .map(|(id, e)| match *e {
            Elem::Hole => None,
            Elem::Undefined => Some(V::Undefined),
            Elem::Int(n) => Some(V::Int(n)),
            Elem::Str(s) => Some(V::Str(usize::from(s) % STRINGS.len())),
            Elem::Obj { k, s } => Some(V::Obj {
                id,
                k,
                s: usize::from(s) % STRINGS.len(),
            }),
        })
        .collect();
    let proto_at = |i: usize| -> Option<V> {
        // The last write to an index wins, as in the script.
        proto.iter().rev().find(|&&(j, _)| j == i).map(|&(_, v)| v)
    };
    let own_at = |i: usize| own.get(i).copied().flatten();
    let before: Vec<Option<V>> = (0..len)
        .map(|i| own_at(i).or_else(|| proto_at(i)))
        .collect();
    let mutate_at = match input.cmp {
        Cmp::Mutate(at) => Some(usize::from(at) % (len + 3)),
        _ => None,
    };
    let end = (len + 2).max(mutate_at.map_or(0, |m| m + 1));

    // The script.
    let mut src = String::new();
    src.push_str("var S = [");
    for (i, s) in STRINGS.iter().enumerate() {
        if i > 0 {
            src.push(',');
        }
        src.push_str(&js_str(s));
    }
    src.push_str("];\n");
    src.push_str(
        "function mk(k, id, s) { return { k: k, id: id, toString: function () { return S[s]; } }; }\n\
         function sx(x) { for (var j = 0; j < S.length; j++) if (S[j] === x) return j; return -1; }\n\
         function kk(x) { return typeof x === 'object' ? x.k : typeof x === 'number' ? x : sx(x); }\n\
         function tok(x) { if (x === undefined) return 'u'; if (x === 'm') return 'm';\n\
           if (typeof x === 'object') return 'o' + x.id; if (typeof x === 'number') return 'n' + x;\n\
           return 's' + sx(x); }\n\
         var calls = 0, bad = '';\n\
         function chk(x, y) { if (x === undefined || y === undefined) bad = '!'; }\n",
    );
    src.push_str(if input.array_like {
        "var a = {};\n"
    } else {
        "var a = [];\n"
    });
    for (i, v) in own.iter().enumerate() {
        if let Some(v) = v {
            writeln!(src, "a[{i}] = {};", js_val(*v)).unwrap();
        }
    }
    writeln!(src, "a.length = {len};").unwrap();
    let proto_obj = if input.array_like {
        "Object.prototype"
    } else {
        "Array.prototype"
    };
    for &(i, v) in &proto {
        writeln!(src, "{proto_obj}[{i}] = {};", js_val(v)).unwrap();
    }
    let cmp_src = match &input.cmp {
        Cmp::Default => String::new(),
        Cmp::Asc => "function (x, y) { calls++; chk(x, y); return kk(x) - kk(y); }".into(),
        Cmp::Desc => "function (x, y) { calls++; chk(x, y); return kk(y) - kk(x); }".into(),
        Cmp::AscString => "function (x, y) { calls++; chk(x, y); return String(kk(x) - kk(y)); }".into(),
        Cmp::AscValueOf => "function (x, y) { calls++; chk(x, y); var d = kk(x) - kk(y); \
                            return { valueOf: function () { return d; } }; }"
            .into(),
        Cmp::AscHuge => "function (x, y) { calls++; chk(x, y); return (kk(x) - kk(y)) * 1e308; }".into(),
        Cmp::AscNegZero => "function (x, y) { calls++; chk(x, y); return -(kk(y) - kk(x)); }".into(),
        Cmp::ThrowAt(n) => format!(
            "function (x, y) {{ calls++; chk(x, y); if (calls === {}) throw new RangeError('stop'); \
             return kk(x) - kk(y); }}",
            u32::from(*n % 64) + 1
        ),
        Cmp::NotCallable(n) => ["null", "{}", "1", "'f'"][usize::from(*n % 4)].into(),
        Cmp::Table(t) => {
            let t: Vec<String> = t.iter().take(16).map(|x| x.to_string()).collect();
            let t = if t.is_empty() { "0".into() } else { t.join(",") };
            format!("function (x, y) {{ chk(x, y); var t = [{t}]; return t[calls++ % t.length]; }}")
        }
        Cmp::Mutate(_) => format!(
            "function (x, y) {{ calls++; chk(x, y); a[{}] = 'm'; return kk(x) - kk(y); }}",
            mutate_at.unwrap()
        ),
    };
    writeln!(
        src,
        "var threw = '-';\n\
         try {{ Array.prototype.sort.call(a, {cmp_src}); }}\n\
         catch (e) {{ threw = e instanceof TypeError ? 'T' : e instanceof RangeError ? 'R' : 'X'; }}\n\
         var out = threw + ';' + a.length + ';';\n\
         for (var i = 0; i < {end}; i++) out += (i ? ',' : '') + ((i in a) ? tok(a[i]) : '_');\n\
         out += ';' + calls + bad;"
    )
    .unwrap();

    let mut engine = Engine::with_options(Options {
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 14,
        gc_stress,
    })
    .expect("engine");
    FIRED.store(false, Ordering::SeqCst);
    *watchdog().lock().unwrap() = Some((engine.interrupt_handle(), Instant::now()));
    let r = engine.run(&src);
    *watchdog().lock().unwrap() = None;
    match r {
        Ok(()) => {}
        Err(Error::Terminated) if FIRED.load(Ordering::SeqCst) => return,
        // A full heap is a legitimate outcome for a small heap.
        Err(Error::OutOfMemory) => return,
        Err(e) => panic!("the script failed: {e}\n{src}"),
    }
    let Some(JsValue::String(out)) = engine.global("out") else {
        panic!("no result\n{src}");
    };
    let mut parts = out.split(';');
    let threw = parts.next().unwrap();
    let length: usize = parts.next().unwrap().parse().unwrap();
    let cells: Vec<&str> = parts.next().unwrap().split(',').collect();
    let calls = parts.next().unwrap();
    assert!(
        !calls.ends_with('!'),
        "the comparator saw undefined\n{out}\n{src}"
    );
    let calls: u32 = calls.parse().unwrap();
    assert_eq!(cells.len(), end, "{out}\n{src}");
    let show = |v: Option<V>| v.map_or("_".to_string(), V::token);

    // The receiver unchanged: past `len` only the prototype shows.
    let unchanged = |what: &str| {
        assert_eq!(length, len, "{what}: length\n{out}\n{src}");
        for (i, cell) in cells.iter().enumerate() {
            let want = if i < len { before[i] } else { proto_at(i) };
            assert_eq!(*cell, show(want), "{what}: index {i}\n{out}\n{src}");
        }
    };

    if let Cmp::NotCallable(_) = input.cmp {
        assert_eq!(threw, "T", "a non-callable comparator\n{out}\n{src}");
        assert_eq!(calls, 0);
        unchanged("non-callable comparator");
        return;
    }
    if let Cmp::ThrowAt(n) = input.cmp {
        let n = u32::from(n % 64) + 1;
        if threw != "-" {
            assert_eq!(threw, "R", "{out}\n{src}");
            assert_eq!(calls, n, "{out}\n{src}");
            unchanged("throwing comparator");
            return;
        }
        assert!(calls < n, "{out}\n{src}");
    }
    assert_eq!(threw, "-", "{out}\n{src}");

    // The present values, in index order.
    let items: Vec<V> = before.iter().flatten().copied().collect();
    let count = items.len();
    if input.cmp.is_default() || input.cmp.is_consistent() {
        // Undefined last; the rest stably by text or by key.
        let mut sorted = items.clone();
        let desc = matches!(input.cmp, Cmp::Desc);
        sorted.sort_by(|&x, &y| {
            use std::cmp::Ordering::*;
            match (x == V::Undefined, y == V::Undefined) {
                (true, true) => Equal,
                (true, false) => Greater,
                (false, true) => Less,
                _ if input.cmp.is_default() => x.text().cmp(&y.text()),
                _ if desc => y.key().cmp(&x.key()),
                _ => x.key().cmp(&y.key()),
            }
        });
        let mutated = mutate_at.filter(|_| calls > 0);
        let want_len = match mutated {
            Some(m) if !input.array_like && m >= len => m + 1,
            _ => len,
        };
        assert_eq!(length, want_len, "length\n{out}\n{src}");
        for (i, cell) in cells.iter().enumerate() {
            let want = if i < count {
                Some(sorted[i])
            } else if i < len {
                proto_at(i)
            } else if mutated == Some(i) {
                Some(V::Marker)
            } else {
                proto_at(i)
            };
            assert_eq!(*cell, show(want), "index {i}\n{out}\n{src}");
        }
        if count < 2 {
            assert_eq!(calls, 0, "nothing to compare\n{out}\n{src}");
        }
    } else {
        // Inconsistent: a permutation of the present values, then the
        // deleted tail.
        assert_eq!(length, len, "length\n{out}\n{src}");
        let mut got: Vec<String> = cells[..count].iter().map(|c| c.to_string()).collect();
        let mut want: Vec<String> = items.iter().map(|v| v.token()).collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "not a permutation\n{out}\n{src}");
        for (i, cell) in cells.iter().enumerate().skip(count) {
            assert_eq!(*cell, show(proto_at(i)), "index {i}\n{out}\n{src}");
        }
    }
});

impl Cmp {
    fn is_default(&self) -> bool {
        matches!(self, Cmp::Default)
    }

    /// A comparator whose order the model knows.
    fn is_consistent(&self) -> bool {
        matches!(
            self,
            Cmp::Asc
                | Cmp::Desc
                | Cmp::AscString
                | Cmp::AscValueOf
                | Cmp::AscHuge
                | Cmp::AscNegZero
                | Cmp::ThrowAt(_)
                | Cmp::Mutate(_)
        )
    }
}
