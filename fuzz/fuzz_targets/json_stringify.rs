//! `JSON.stringify` (ECMA-262 §25.5.2, task 1.13i) on generated values,
//! checked against a model of the spec algorithm written here (side task
//! `side-json-stringify-fuzz`).
//!
//! The input becomes a value tree and the arguments of one call. Values
//! are the primitives (signed zeros, NaN, the infinities, exponent forms
//! and the largest and smallest doubles among the numbers; strings full of
//! control characters, quotes, backslashes, U+2028 and lone or paired
//! surrogates), symbols, functions, `Number`, `String` and `Boolean`
//! objects, arrays with holes and a named extra property, and plain
//! objects whose keys mix array indices (in any insertion order),
//! not-quite indices (`"01"`, `"-0"`, `"4294967295"`) and other names,
//! with non-enumerable properties, enumerable getters, getters that
//! throw (under non-index keys: accessor elements don't exist yet,
//! D-071), symbol keys and inherited properties. Objects can have a
//! `toJSON` method that returns another value or the key it was called
//! with, and a value can point back at an object that contains it.
//!
//! The replacer is missing, junk, a function (which logs every key it is
//! called with, and can drop the key `"b"` or turn strings into their
//! length) or an array of strings, numbers, `Number` and `String` objects
//! and junk; the space is missing, junk, a number, a string (cut at ten
//! units) or a wrapper of either.
//!
//! The target checks the result (text, `undefined`, the `TypeError` of a
//! cycle or the value a getter threw) and, for a replacer function, the
//! keys it saw in order. The model follows the spec steps one by one:
//! `toJSON` before the replacer, wrappers unwrapped after it, a property
//! list applying to objects but not arrays and reading non-enumerable and
//! inherited properties, keys in OrdinaryOwnPropertyKeys order, the gap
//! layout, and QuoteJSONString's escapes.
//!
//! The engine is reused between inputs, like the `math_builtins` target:
//! the scripts only reassign the same globals. Running out of heap ends
//! the input (and the engine); any other failure is a bug.
#![no_main]

use std::cell::RefCell;
use std::fmt::Write as _;

use arbitrary::{Result as ArbResult, Unstructured};
use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// Numbers: source text, ToString of the value, and whether it is finite.
const NUMBERS: [(&str, &str, bool); 24] = [
    ("0", "0", true),
    ("-0", "0", true),
    ("1", "1", true),
    ("-1", "-1", true),
    ("2", "2", true),
    ("10", "10", true),
    ("1.5", "1.5", true),
    ("0.1", "0.1", true),
    ("0.30000000000000004", "0.30000000000000004", true),
    ("-2.5e-7", "-2.5e-7", true),
    ("0.000001", "0.000001", true),
    ("1e-7", "1e-7", true),
    ("1e20", "100000000000000000000", true),
    ("1e21", "1e+21", true),
    ("123456789.125", "123456789.125", true),
    ("5e-324", "5e-324", true),
    ("1.7976931348623157e308", "1.7976931348623157e+308", true),
    ("9007199254740993", "9007199254740992", true),
    ("4294967295", "4294967295", true),
    ("-2147483648", "-2147483648", true),
    ("2147483648", "2147483648", true),
    ("NaN", "NaN", false),
    ("Infinity", "Infinity", false),
    ("-Infinity", "-Infinity", false),
];

/// Property keys. `"b"` is the one a replacer can drop.
const KEYS: [&str; 24] = [
    "a",
    "b",
    "c",
    "x",
    "toString",
    "length",
    "0",
    "1",
    "2",
    "10",
    "01",
    "-0",
    "1.5",
    "4294967294",
    "4294967295",
    "",
    "\u{e9}",
    "\"q",
    "\\",
    "\n",
    "\u{7f}",
    "\u{2028}",
    "\u{1f600}",
    "a b",
];

/// Code units strings are made of, besides arbitrary ones.
const UNITS: [u16; 28] = [
    0x00, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x1F, 0x20, 0x22, 0x27, 0x2F, 0x5C, 0x7F, 0x41, 0x61,
    0xE9, 0x2028, 0x2029, 0xD800, 0xDBFF, 0xDC00, 0xDFFF, 0xD83D, 0xDE00, 0xFEFF, 0xFFFF, 0x31,
];

/// Numbers for the space argument: source text and the gap length.
const SPACES: [(&str, usize); 12] = [
    ("-1", 0),
    ("0", 0),
    ("-0", 0),
    ("0.9", 0),
    ("1", 1),
    ("2.9", 2),
    ("4", 4),
    ("10", 10),
    ("11", 10),
    ("1e9", 10),
    ("NaN", 0),
    ("Infinity", 10),
];

/// Units a string space is made of (no surrogates: the gap goes into the
/// output unescaped, and the host sees the output as UTF-8).
const GAP_UNITS: [u16; 8] = [0x20, 0x09, 0x0A, 0x2D, 0x61, 0x22, 0xE9, 0x2028];

#[derive(Clone, Debug)]
enum Val {
    Undef,
    Null,
    Bool(bool),
    Num(usize),
    /// An integer only a replacer makes (a string's length).
    Int(usize),
    Str(Vec<u16>),
    Sym,
    Func,
    NumObj(usize),
    StrObj(Vec<u16>),
    BoolObj(bool),
    /// An array: elements (`None` is a hole) and whether it also has a
    /// named property.
    Arr(Vec<Option<Val>>, bool),
    Obj(Box<ObjNode>),
    /// An object whose (non-enumerable) `toJSON` returns this value.
    ToJson(Box<Val>),
    /// An object whose `toJSON` returns the key it is called with.
    ToJsonKey,
    /// An array or object that contains this value: `n` levels up,
    /// modulo the number of them.
    Cycle(u8),
}

#[derive(Clone, Debug)]
struct ObjNode {
    /// Own properties in creation order, keys distinct.
    props: Vec<(usize, Prop)>,
    /// Enumerable data properties of its prototype, keys distinct.
    proto: Vec<(usize, Val)>,
    /// Whether it also has a symbol-keyed property.
    sym: bool,
}

#[derive(Clone, Debug)]
enum Prop {
    Data(Val),
    Hidden(Val),
    Getter(Val),
    Throws,
}

#[derive(Debug)]
enum Replacer {
    None,
    Junk(u8),
    Func { drop_b: bool, str_len: bool },
    List(Vec<Item>),
}

#[derive(Debug)]
enum Item {
    Key(usize),
    Num(usize),
    NumObj(usize),
    StrObj(usize),
    Junk(u8),
}

#[derive(Debug)]
enum Space {
    None,
    Junk(u8),
    Num(usize),
    NumObj(usize),
    Str(Vec<u16>),
    StrObj(Vec<u16>),
}

struct Gen<'a, 'b> {
    u: &'a mut Unstructured<'b>,
    budget: u32,
}

impl Gen<'_, '_> {
    fn string(&mut self, max: usize) -> ArbResult<Vec<u16>> {
        let len = self.u.int_in_range(0..=max)?;
        let mut s = Vec::with_capacity(len);
        for _ in 0..len {
            s.push(if self.u.ratio(3, 4)? {
                UNITS[self.u.choose_index(UNITS.len())?]
            } else {
                self.u.arbitrary()?
            });
        }
        Ok(s)
    }

    /// A value `depth` levels down, inside `holders` arrays and objects.
    fn val(&mut self, depth: u32, holders: u32) -> ArbResult<Val> {
        let compound = self.budget > 0 && depth < 6;
        let top = if compound { 17 } else { 10 };
        let tag = self.u.int_in_range(0..=top)?;
        if tag > 10 {
            self.budget -= 1;
        }
        Ok(match tag {
            0 => Val::Undef,
            1 => Val::Null,
            2 => Val::Bool(self.u.arbitrary()?),
            3 | 4 => Val::Num(self.u.choose_index(NUMBERS.len())?),
            5 | 6 => Val::Str(self.string(12)?),
            7 => match self.u.int_in_range(0..=2)? {
                0 => Val::NumObj(self.u.choose_index(NUMBERS.len())?),
                1 => Val::StrObj(self.string(6)?),
                _ => Val::BoolObj(self.u.arbitrary()?),
            },
            8 => {
                if self.u.arbitrary()? {
                    Val::Sym
                } else {
                    Val::Func
                }
            }
            9 => Val::ToJsonKey,
            10 => {
                if holders == 0 {
                    Val::Null
                } else {
                    Val::Cycle(self.u.arbitrary()?)
                }
            }
            11 | 12 => {
                let len = self.u.int_in_range(0..=6)?;
                let mut items = Vec::with_capacity(len);
                for _ in 0..len {
                    items.push(if self.u.ratio(1, 5)? {
                        None
                    } else {
                        Some(self.val(depth + 1, holders + 1)?)
                    });
                }
                Val::Arr(items, self.u.ratio(1, 4)?)
            }
            13..=16 => {
                let mut node = ObjNode {
                    props: Vec::new(),
                    proto: Vec::new(),
                    sym: self.u.ratio(1, 6)?,
                };
                for _ in 0..self.u.int_in_range(0..=7)? {
                    let key = self.u.choose_index(KEYS.len())?;
                    // Accessors under array-index keys don't exist yet
                    // (D-071): defining one fails uncatchably.
                    let index = is_index(&key_units(key)).is_some();
                    let prop = match self.u.int_in_range(0..=9)? {
                        0 => Prop::Hidden(self.val(depth + 1, holders + 1)?),
                        1 if !index => Prop::Getter(self.val(depth + 1, holders + 1)?),
                        2 if !index => Prop::Throws,
                        _ => Prop::Data(self.val(depth + 1, holders + 1)?),
                    };
                    if !node.props.iter().any(|(k, _)| *k == key) {
                        node.props.push((key, prop));
                    }
                }
                if self.u.ratio(1, 4)? {
                    for _ in 0..self.u.int_in_range(1..=3)? {
                        let key = self.u.choose_index(KEYS.len())?;
                        let v = self.val(depth + 1, holders + 1)?;
                        if !node.proto.iter().any(|(k, _)| *k == key) {
                            node.proto.push((key, v));
                        }
                    }
                }
                Val::Obj(Box::new(node))
            }
            _ => Val::ToJson(Box::new(self.val(depth + 1, holders)?)),
        })
    }

    fn replacer(&mut self) -> ArbResult<Replacer> {
        Ok(match self.u.int_in_range(0..=5)? {
            0 | 1 => Replacer::None,
            2 => Replacer::Junk(self.u.int_in_range(0..=4)?),
            3 => Replacer::Func {
                drop_b: self.u.arbitrary()?,
                str_len: self.u.arbitrary()?,
            },
            _ => {
                let mut items = Vec::new();
                for _ in 0..self.u.int_in_range(0..=8)? {
                    items.push(match self.u.int_in_range(0..=7)? {
                        0..=3 => Item::Key(self.u.choose_index(KEYS.len())?),
                        4 => Item::Num(self.u.choose_index(NUMBERS.len())?),
                        5 => Item::NumObj(self.u.choose_index(NUMBERS.len())?),
                        6 => Item::StrObj(self.u.choose_index(KEYS.len())?),
                        _ => Item::Junk(self.u.int_in_range(0..=4)?),
                    });
                }
                Replacer::List(items)
            }
        })
    }

    fn space(&mut self) -> ArbResult<Space> {
        let gap = |g: &mut Self| -> ArbResult<Vec<u16>> {
            let len = g.u.int_in_range(0..=14)?;
            (0..len)
                .map(|_| Ok(GAP_UNITS[g.u.choose_index(GAP_UNITS.len())?]))
                .collect()
        };
        Ok(match self.u.int_in_range(0..=6)? {
            0 | 1 => Space::None,
            2 => Space::Junk(self.u.int_in_range(0..=4)?),
            3 => Space::Num(self.u.choose_index(SPACES.len())?),
            4 => Space::NumObj(self.u.choose_index(SPACES.len())?),
            5 => Space::Str(gap(self)?),
            _ => Space::StrObj(gap(self)?),
        })
    }
}

fn key_units(k: usize) -> Vec<u16> {
    KEYS[k].encode_utf16().collect()
}

/// A JavaScript expression for string `s`: a literal with every unit
/// escaped, or a `String.fromCharCode` call when `s` has a lone surrogate
/// (string literals can't hold one yet, D-044).
fn literal(s: &[u16]) -> String {
    if char::decode_utf16(s.iter().copied()).any(|c| c.is_err()) {
        let codes: Vec<String> = s.iter().map(|u| format!("0x{u:x}")).collect();
        return format!("String.fromCharCode({})", codes.join(", "));
    }
    let mut out = String::from("\"");
    for &u in s {
        let _ = write!(out, "\\u{u:04x}");
    }
    out.push('"');
    out
}

fn junk(n: u8) -> &'static str {
    ["true", "null", "({})", "Symbol(\"j\")", "undefined"][usize::from(n) % 5]
}

/// Writes the statements that build a value, returning an expression for
/// it.
struct Emit {
    src: String,
    next: u32,
    /// Variables of the arrays and objects being built, outermost first.
    holders: Vec<String>,
}

impl Emit {
    fn fresh(&mut self) -> String {
        self.next += 1;
        format!("v{}", self.next)
    }

    fn val(&mut self, v: &Val) -> String {
        match v {
            Val::Undef => "undefined".into(),
            Val::Null => "null".into(),
            Val::Bool(b) => b.to_string(),
            Val::Num(i) => format!("({})", NUMBERS[*i].0),
            Val::Int(n) => n.to_string(),
            Val::Str(s) => literal(s),
            Val::Sym => "Symbol(\"s\")".into(),
            Val::Func => "(function () { return 1; })".into(),
            Val::NumObj(i) => format!("new Number({})", NUMBERS[*i].0),
            Val::StrObj(s) => format!("new String({})", literal(s)),
            Val::BoolObj(b) => format!("new Boolean({b})"),
            Val::ToJsonKey => {
                "Object.defineProperty({}, \"toJSON\", { value: function (k) { return k; } })"
                    .into()
            }
            Val::Cycle(n) => {
                let len = self.holders.len();
                self.holders[len - 1 - usize::from(*n) % len].clone()
            }
            Val::ToJson(inner) => {
                let e = self.val(inner);
                let name = self.fresh();
                let _ = writeln!(
                    self.src,
                    "var {name} = Object.defineProperty({{}}, \"toJSON\", \
                     {{ value: function () {{ return {e}; }} }});"
                );
                name
            }
            Val::Arr(items, extra) => {
                let name = self.fresh();
                let _ = writeln!(
                    self.src,
                    "var {name} = []; {name}.length = {};",
                    items.len()
                );
                self.holders.push(name.clone());
                for (i, item) in items.iter().enumerate() {
                    if let Some(item) = item {
                        let e = self.val(item);
                        let _ = writeln!(self.src, "{name}[{i}] = {e};");
                    }
                }
                if *extra {
                    let _ = writeln!(self.src, "{name}.x = 1;");
                }
                self.holders.pop();
                name
            }
            Val::Obj(node) => {
                let name = self.fresh();
                if node.proto.is_empty() {
                    let _ = writeln!(self.src, "var {name} = {{}};");
                } else {
                    let p = self.fresh();
                    let _ = writeln!(self.src, "var {p} = {{}}; var {name} = Object.create({p});");
                    self.holders.push(name.clone());
                    for (k, v) in &node.proto {
                        let e = self.val(v);
                        let _ = writeln!(self.src, "{p}[{}] = {e};", literal(&key_units(*k)));
                    }
                    self.holders.pop();
                }
                self.holders.push(name.clone());
                for (k, prop) in &node.props {
                    let key = literal(&key_units(*k));
                    match prop {
                        Prop::Data(v) => {
                            let e = self.val(v);
                            let _ = writeln!(self.src, "{name}[{key}] = {e};");
                        }
                        Prop::Hidden(v) => {
                            let e = self.val(v);
                            let _ = writeln!(
                                self.src,
                                "Object.defineProperty({name}, {key}, \
                                 {{ value: {e}, writable: true, configurable: true }});"
                            );
                        }
                        Prop::Getter(v) => {
                            let e = self.val(v);
                            let _ = writeln!(
                                self.src,
                                "Object.defineProperty({name}, {key}, {{ get: function () \
                                 {{ return {e}; }}, enumerable: true, configurable: true }});"
                            );
                        }
                        Prop::Throws => {
                            let _ = writeln!(
                                self.src,
                                "Object.defineProperty({name}, {key}, {{ get: function () \
                                 {{ throw MARK; }}, enumerable: true, configurable: true }});"
                            );
                        }
                    }
                }
                if node.sym {
                    let _ = writeln!(self.src, "{name}[Symbol(\"k\")] = 1;");
                }
                self.holders.pop();
                name
            }
        }
    }
}

fn replacer_source(r: &Replacer) -> String {
    match r {
        Replacer::None => "undefined".into(),
        Replacer::Junk(n) => junk(*n).into(),
        Replacer::Func { drop_b, str_len } => {
            let mut s = String::from("function (k, v) { log.push(k); ");
            if *drop_b {
                s.push_str("if (k === \"b\") return undefined; ");
            }
            if *str_len {
                s.push_str("if (typeof v === \"string\") return v.length; ");
            }
            s.push_str("return v; }");
            s
        }
        Replacer::List(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|i| match i {
                    Item::Key(k) => literal(&key_units(*k)),
                    Item::Num(n) => NUMBERS[*n].0.to_owned(),
                    Item::NumObj(n) => format!("new Number({})", NUMBERS[*n].0),
                    Item::StrObj(k) => format!("new String({})", literal(&key_units(*k))),
                    Item::Junk(n) => junk(*n).to_owned(),
                })
                .collect();
            format!("[{}]", parts.join(", "))
        }
    }
}

fn space_source(s: &Space) -> String {
    match s {
        Space::None => "undefined".into(),
        Space::Junk(n) => junk(*n).into(),
        Space::Num(i) => SPACES[*i].0.into(),
        Space::NumObj(i) => format!("new Number({})", SPACES[*i].0),
        Space::Str(g) => literal(g),
        Space::StrObj(g) => format!("new String({})", literal(g)),
    }
}

// ---------------------------------------------------------------------
// The model.

/// Why serialization stopped.
#[derive(Debug, PartialEq)]
enum Fail {
    /// A cycle.
    Type,
    /// A getter threw `MARK`.
    Thrown,
}

struct State {
    func: Option<(bool, bool)>,
    list: Option<Vec<Vec<u16>>>,
    gap: Vec<u16>,
    indent: Vec<u16>,
    log: Vec<Vec<u16>>,
    out: Vec<u16>,
}

/// CanonicalNumericString and below 2^32 - 1: an array index.
fn is_index(k: &[u16]) -> Option<u32> {
    let s = String::from_utf16(k).ok()?;
    let n: u32 = s.parse().ok()?;
    (n != u32::MAX && n.to_string() == s).then_some(n)
}

/// QuoteJSONString (§25.5.2.3).
fn quote(out: &mut Vec<u16>, s: &[u16]) {
    out.push(0x22);
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let short = match c {
            0x08 => Some('b'),
            0x09 => Some('t'),
            0x0A => Some('n'),
            0x0C => Some('f'),
            0x0D => Some('r'),
            0x22 => Some('"'),
            0x5C => Some('\\'),
            _ => None,
        };
        if let Some(e) = short {
            out.push(0x5C);
            out.push(e as u16);
        } else if (0xD800..0xDC00).contains(&c)
            && s.get(i + 1).is_some_and(|t| (0xDC00..0xE000).contains(t))
        {
            out.push(c);
            out.push(s[i + 1]);
            i += 1;
        } else if c < 0x20 || (0xD800..0xE000).contains(&c) {
            out.extend(format!("\\u{c:04x}").encode_utf16());
        } else {
            out.push(c);
        }
        i += 1;
    }
    out.push(0x22);
}

/// Where SerializeJSONProperty gets its value from.
enum Holder<'a> {
    Root(&'a Val),
    Obj(&'a ObjNode),
    Arr(&'a [Option<Val>]),
}

/// Get(holder, key) for the holders the tree has.
fn get(holder: &Holder<'_>, key: &[u16]) -> Result<Val, Fail> {
    match holder {
        Holder::Root(v) => Ok((*v).clone()),
        Holder::Arr(items) => {
            let i = is_index(key).expect("array keys are indices") as usize;
            Ok(items.get(i).cloned().flatten().unwrap_or(Val::Undef))
        }
        Holder::Obj(node) => {
            for (k, prop) in &node.props {
                if key_units(*k) == key {
                    return match prop {
                        Prop::Data(v) | Prop::Hidden(v) | Prop::Getter(v) => Ok(v.clone()),
                        Prop::Throws => Err(Fail::Thrown),
                    };
                }
            }
            for (k, v) in &node.proto {
                if key_units(*k) == key {
                    return Ok(v.clone());
                }
            }
            Ok(Val::Undef)
        }
    }
}

/// SerializeJSONProperty (§25.5.2.2): whether it appended anything.
fn serialize_property(st: &mut State, key: &[u16], holder: &Holder<'_>) -> Result<bool, Fail> {
    // Step 1.
    let mut value = get(holder, key)?;
    // Step 2: toJSON (only the objects made with one have it).
    match value {
        Val::ToJson(inner) => value = *inner,
        Val::ToJsonKey => value = Val::Str(key.to_vec()),
        _ => {}
    }
    // Step 3.
    if let Some((drop_b, str_len)) = st.func {
        st.log.push(key.to_vec());
        if drop_b && key == [u16::from(b'b')] {
            value = Val::Undef;
        } else if let (true, Val::Str(s)) = (str_len, &value) {
            value = Val::Int(s.len());
        }
    }
    // Step 4.
    match value {
        Val::NumObj(i) => value = Val::Num(i),
        Val::StrObj(s) => value = Val::Str(s),
        Val::BoolObj(b) => value = Val::Bool(b),
        _ => {}
    }
    // Steps 5-12.
    let text: String = match &value {
        Val::Null => "null".into(),
        Val::Bool(b) => b.to_string(),
        Val::Str(s) => {
            quote(&mut st.out, s);
            return Ok(true);
        }
        Val::Num(i) => {
            let (_, s, finite) = NUMBERS[*i];
            if finite { s } else { "null" }.into()
        }
        Val::Int(n) => n.to_string(),
        Val::Cycle(_) => return Err(Fail::Type),
        Val::Arr(items, _) => {
            serialize_array(st, items)?;
            return Ok(true);
        }
        Val::Obj(node) => {
            serialize_object(st, node)?;
            return Ok(true);
        }
        // An object made for toJSON, serialized itself (after a toJSON
        // returned it): its only property is not enumerable, and no
        // property list names it.
        Val::ToJson(_) | Val::ToJsonKey => "{}".into(),
        Val::Undef | Val::Sym | Val::Func => return Ok(false),
        Val::NumObj(_) | Val::StrObj(_) | Val::BoolObj(_) => unreachable!("unwrapped"),
    };
    st.out.extend(text.encode_utf16());
    Ok(true)
}

fn newline_indent(st: &mut State) {
    st.out.push(0x0A);
    let indent = st.indent.clone();
    st.out.extend(indent);
}

/// SerializeJSONObject (§25.5.2.5).
fn serialize_object(st: &mut State, node: &ObjNode) -> Result<(), Fail> {
    let stepback = st.indent.len();
    let gap = st.gap.clone();
    st.indent.extend(gap);
    let keys: Vec<Vec<u16>> = match &st.list {
        Some(list) => list.clone(),
        None => {
            // EnumerableOwnProperties: indices ascending, then the other
            // strings in creation order (symbols are left out).
            let own: Vec<Vec<u16>> = node
                .props
                .iter()
                .filter(|(_, p)| !matches!(p, Prop::Hidden(_)))
                .map(|(k, _)| key_units(*k))
                .collect();
            let mut indices: Vec<(u32, Vec<u16>)> = own
                .iter()
                .filter_map(|k| is_index(k).map(|i| (i, k.clone())))
                .collect();
            indices.sort();
            let mut keys: Vec<Vec<u16>> = indices.into_iter().map(|(_, k)| k).collect();
            keys.extend(own.into_iter().filter(|k| is_index(k).is_none()));
            keys
        }
    };
    st.out.push(u16::from(b'{'));
    let mut any = false;
    for k in keys {
        let start = st.out.len();
        if any {
            st.out.push(u16::from(b','));
        }
        if !st.gap.is_empty() {
            newline_indent(st);
        }
        quote(&mut st.out, &k);
        st.out.push(u16::from(b':'));
        if !st.gap.is_empty() {
            st.out.push(0x20);
        }
        if serialize_property(st, &k, &Holder::Obj(node))? {
            any = true;
        } else {
            st.out.truncate(start);
        }
    }
    st.indent.truncate(stepback);
    if any && !st.gap.is_empty() {
        newline_indent(st);
    }
    st.out.push(u16::from(b'}'));
    Ok(())
}

/// SerializeJSONArray (§25.5.2.6).
fn serialize_array(st: &mut State, items: &[Option<Val>]) -> Result<(), Fail> {
    let stepback = st.indent.len();
    let gap = st.gap.clone();
    st.indent.extend(gap);
    st.out.push(u16::from(b'['));
    for i in 0..items.len() {
        if i > 0 {
            st.out.push(u16::from(b','));
        }
        if !st.gap.is_empty() {
            newline_indent(st);
        }
        let key: Vec<u16> = i.to_string().encode_utf16().collect();
        if !serialize_property(st, &key, &Holder::Arr(items))? {
            st.out.extend("null".encode_utf16());
        }
    }
    st.indent.truncate(stepback);
    if !items.is_empty() && !st.gap.is_empty() {
        newline_indent(st);
    }
    st.out.push(u16::from(b']'));
    Ok(())
}

/// JSON.stringify (§25.5.2.1) on the model: the result as the script
/// reports it, and the keys the replacer function saw.
fn model(root: &Val, replacer: &Replacer, space: &Space) -> (Option<String>, Vec<Vec<u16>>) {
    let mut st = State {
        func: None,
        list: None,
        gap: Vec::new(),
        indent: Vec::new(),
        log: Vec::new(),
        out: Vec::new(),
    };
    match replacer {
        Replacer::Func { drop_b, str_len } => st.func = Some((*drop_b, *str_len)),
        Replacer::List(items) => {
            let mut list: Vec<Vec<u16>> = Vec::new();
            for item in items {
                let s = match item {
                    Item::Key(k) | Item::StrObj(k) => key_units(*k),
                    Item::Num(n) | Item::NumObj(n) => NUMBERS[*n].1.encode_utf16().collect(),
                    Item::Junk(_) => continue,
                };
                if !list.contains(&s) {
                    list.push(s);
                }
            }
            st.list = Some(list);
        }
        Replacer::None | Replacer::Junk(_) => {}
    }
    st.gap = match space {
        Space::Num(i) | Space::NumObj(i) => vec![0x20; SPACES[*i].1],
        Space::Str(g) | Space::StrObj(g) => g[..g.len().min(10)].to_vec(),
        Space::None | Space::Junk(_) => Vec::new(),
    };
    let result = match serialize_property(&mut st, &[], &Holder::Root(root)) {
        Ok(true) => Some(String::from_utf16(&st.out).expect("JSON text is well formed")),
        Ok(false) => None,
        Err(Fail::Type) => Some("!TypeError".into()),
        Err(Fail::Thrown) => Some("!thrown".into()),
    };
    (result, st.log)
}

fn new_engine() -> Engine {
    Engine::with_options(Options {
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 14,
        gc_stress: false,
    })
    .expect("an engine")
}

thread_local! {
    /// The engine every input reuses: setting one up is most of the cost
    /// of a short input.
    static SHARED: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

fn generate(u: &mut Unstructured<'_>) -> ArbResult<(Val, Replacer, Space, u8)> {
    let mut g = Gen { u, budget: 24 };
    let root = g.val(0, 0)?;
    let replacer = g.replacer()?;
    let space = g.space()?;
    let arity = g.u.int_in_range(1..=3)?;
    Ok((root, replacer, space, arity))
}

fuzz_target!(|data: &[u8]| {
    let mut u = Unstructured::new(data);
    let Ok((root, replacer, space, arity)) = generate(&mut u) else {
        return;
    };

    let mut emit = Emit {
        src: String::from("var MARK = {};\nvar log = [];\n"),
        next: 0,
        holders: Vec::new(),
    };
    let root_expr = emit.val(&root);
    // Fewer arguments only when the missing ones would be undefined.
    let mut args = vec![root_expr, replacer_source(&replacer), space_source(&space)];
    let needed = if !matches!(space, Space::None) {
        3
    } else if !matches!(replacer, Replacer::None) {
        2
    } else {
        1
    };
    args.truncate(usize::from(arity).max(needed));
    let _ = write!(
        emit.src,
        "var out;\ntry {{ out = JSON.stringify({}); }}\n\
         catch (e) {{ out = e === MARK ? \"!thrown\" : \"!\" + e.name; }}\n\
         var logged = log.length + \":\" + log.join(\"|\");\n",
        args.join(", ")
    );
    let source = emit.src;

    let (expected, log) = model(&root, &replacer, &space);

    let mut engine = SHARED
        .with(|s| s.borrow_mut().take())
        .unwrap_or_else(new_engine);
    match engine.run(&source) {
        Ok(()) => {}
        Err(Error::OutOfMemory) => return,
        Err(e) => panic!("{e:?}\n{source}"),
    }
    let got = engine.global("out");
    let want = match expected {
        Some(s) => JsValue::String(s),
        None => JsValue::Undefined,
    };
    assert_eq!(got, Some(want), "JSON.stringify result\n{source}");
    if matches!(replacer, Replacer::Func { .. }) {
        let keys: Vec<String> = log
            .iter()
            .map(|k| String::from_utf16(k).expect("keys are well formed"))
            .collect();
        let want = format!("{}:{}", keys.len(), keys.join("|"));
        assert_eq!(
            engine.global("logged"),
            Some(JsValue::String(want)),
            "keys the replacer saw\n{source}"
        );
    }
    SHARED.with(|s| *s.borrow_mut() = Some(engine));
});
