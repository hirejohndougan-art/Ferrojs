//! The `JSON` object (ECMA-262 §25.5): `JSON.parse` and
//! `JSON.stringify`, task 1.13i (D-126).
//!
//! **Parsing** works on the code units of ToString(text) with a parser
//! of its own (JSON is a strict subset of the ECMAScript grammar the
//! compiler parses, §25.5.1 step 2-3) and builds the values as it goes:
//! objects through CreateDataProperty in source order, so a repeated key
//! keeps its first position and its last value, as evaluating the object
//! literal would. Nesting is handled with an explicit stack, not
//! recursion; each open container is a temporary ([`keep`]) until it has
//! been stored in its parent. Object keys are atoms (like every named
//! key, D-070).
//!
//! **Stringifying** appends to one buffer of code units. A member whose
//! value serializes to `undefined` is written and then cut off again, so
//! no list of partial strings is built.
//!
//! **Depth.** The reviver walk (InternalizeJSONProperty) and
//! SerializeJSONProperty recurse in Rust. The levels are counted in
//! `Interp::json_depth`, shared by nested calls (a `toJSON` or reviver
//! that calls `JSON` again); past [`MAX_DEPTH`] levels in all they throw
//! a `RangeError`, as engines do when their stack runs out.

use std::collections::HashSet;
use std::rc::Rc;

use ferrojs_bytecode::number;
use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_core::gc::{Global, Scope};
use ferrojs_core::AllocError;
use ferrojs_value::{HeapRef, Kind, Value};

use super::array::{length_of, poll};
use super::props::{
    self, get, get_own_property, is_callable, keep, key_of_units, key_value, object_of,
    own_property_keys, PropKey,
};
use super::{define_value, new_builtin, value_of, Builtin, ErrorType, METHOD};
use crate::interp::{cell_of, Interp, Intrinsics, MAX_STRING_UNITS};
use crate::object::Descriptor;
use crate::shape::Attrs;
use crate::{elements, object, CellKind, JsString, Object, RootedValue, Tables};

/// How deep the reviver walk and `stringify` may nest, all running
/// calls together.
const MAX_DEPTH: u32 = 2000;

/// Runs `JSON.parse` or `JSON.stringify`.
pub(super) fn call(it: &mut Interp<'_, '_>, b: Builtin, args: &[Value]) -> Completion {
    let arg = |i: usize| args.get(i).copied().unwrap_or(Value::UNDEFINED);
    match b {
        Builtin::JsonParse => parse(it, arg(0), arg(1)),
        Builtin::JsonStringify => stringify(it, arg(0), arg(1), arg(2)),
        _ => it.fail(),
    }
}

/// Makes %JSON% (§25.5) and installs it as the global `JSON`.
pub(super) fn install(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    global: &Global<Object>,
) -> Result<(), ()> {
    // Its [[Prototype]] is %Object.prototype% (§25.5).
    let json = s.scope(|n| -> Result<Global<Object>, ()> {
        let p = n.root(intr.object_prototype.get(n.nogc()));
        let o = object::new_object(n, tables, Some(p), object::DEFAULT_INLINE)
            .map_err(|_| ())?
            .bind(n.nogc());
        Ok(n.nogc().global(o))
    })?;
    for (b, name, length) in [
        (Builtin::JsonParse, "parse", 2),
        (Builtin::JsonStringify, "stringify", 3),
    ] {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &json, name, fv, METHOD)?;
    }
    // JSON[@@toStringTag] = "JSON", configurable only (§25.5.3).
    let sym = intr.symbols.as_ref().ok_or(())?;
    let tag =
        crate::symbol::value(sym.well_known[super::WellKnown::ToStringTag as usize].get(s.nogc()));
    super::symbol::define_symbol_or_name(s, tables, &json, super::symbol::Key::Symbol(tag), |n| {
        let t = crate::string::alloc_str(n, "JSON")
            .map(|t| t.bind(n.nogc()))
            .map(|t| n.root(t));
        match t {
            Ok(t) => Descriptor::data(RootedValue::String(t), Attrs::CONFIGURABLE),
            Err(_) => Descriptor::default(),
        }
    })?;
    let v = value_of(&json, s);
    define_value(s, tables, global, "JSON", v, METHOD)
}

// ---------------------------------------------------------------------
// Shared helpers.

/// IsArray (§7.2.2): an Array exotic object (there are no proxies).
fn is_array(it: &Interp<'_, '_>, v: Value) -> bool {
    object_of(it, v).is_some_and(|o| elements::is_array(it.s.nogc(), o))
}

/// The keys EnumerableOwnProperties(`o`, key) (§7.3.23) returns: own
/// enumerable string keys, indices first. Atoms live as long as the
/// engine and indices aren't cells, so the list needs no rooting.
fn enumerable_keys(it: &Interp<'_, '_>, o: Value) -> Vec<PropKey> {
    let mut keys = own_property_keys(it, o);
    keys.retain(|&k| {
        k.is_string()
            && get_own_property(it, o, k).is_some_and(|(_, a)| a.contains(Attrs::ENUMERABLE))
    });
    keys
}

/// O.\[\[Delete\]\](`k`) (OrdinaryDelete, §10.1.10) of object `o`,
/// whether it was deleted.
fn delete(it: &mut Interp<'_, '_>, o: Value, k: PropKey) -> Result<bool, Thrown> {
    let nogc = it.s.nogc();
    let Some(obj) = cell_of::<Object>(nogc, o, CellKind::Object) else {
        return it.fail();
    };
    match k {
        PropKey::Index(i) => Ok(elements::delete(nogc, obj, i)),
        PropKey::Name(a) | PropKey::Symbol(a) => {
            let done = it.s.scope(|n| -> Result<bool, AllocError> {
                let nogc = n.nogc();
                let obj = n.root(cell_of::<Object>(nogc, o, CellKind::Object).expect("checked"));
                let k = n.root(nogc.handle::<JsString>(a).expect("a live key"));
                object::delete(n, obj, k)
            });
            done.map_err(|_| it.out_of_memory())
        }
    }
}

/// Runs `f` one JSON nesting level deeper: a `RangeError` past
/// [`MAX_DEPTH`].
fn nested<T>(
    it: &mut Interp<'_, '_>,
    f: impl FnOnce(&mut Interp<'_, '_>) -> Result<T, Thrown>,
) -> Result<T, Thrown> {
    if it.json_depth >= MAX_DEPTH {
        return Err(it.throw_error(ErrorType::Range, "JSON nesting is too deep"));
    }
    it.json_depth += 1;
    let r = f(it);
    it.json_depth -= 1;
    r
}

// ---------------------------------------------------------------------
// JSON.parse (§25.5.1).

/// `JSON.parse(text, reviver)` (§25.5.1).
fn parse(it: &mut Interp<'_, '_>, text: Value, reviver: Value) -> Completion {
    // Step 1. Let jsonString be ? ToString(text).
    let units = props::to_string(it, text)?;
    // Steps 2-5. Parse it as a JSON text and evaluate it.
    let unfiltered = Parser {
        src: &units,
        pos: 0,
    }
    .parse_text(it)?;
    // Step 6. If IsCallable(reviver) is true.
    if !is_callable(it, reviver) {
        return Ok(unfiltered);
    }
    keep(it, unfiltered)?;
    // Step 6a. Let root be OrdinaryObjectCreate(%Object.prototype%).
    let op = Value::object(HeapRef(
        it.intrinsics.object_prototype.get(it.s.nogc()).offset(),
    ));
    let root = props::new_object(it, op)?;
    keep(it, root)?;
    // Step 6b-c. CreateDataPropertyOrThrow(root, "", unfiltered).
    let empty = PropKey::Name(props::atom(it, "")?);
    props::create_data_property_or_throw(it, root, empty, unfiltered)?;
    // Step 6d. Return ? InternalizeJSONProperty(root, "", reviver).
    internalize(it, root, empty, reviver)
}

/// InternalizeJSONProperty(`holder`, `name`, `reviver`) (§25.5.1.1).
/// `holder` and `reviver` must be reachable.
fn internalize(
    it: &mut Interp<'_, '_>,
    holder: Value,
    name: PropKey,
    reviver: Value,
) -> Completion {
    nested(it, |it| internalize_level(it, holder, name, reviver))
}

/// One level of [`internalize`].
fn internalize_level(
    it: &mut Interp<'_, '_>,
    holder: Value,
    name: PropKey,
    reviver: Value,
) -> Completion {
    let mark = it.temps_mark();
    // Step 1. Let val be ? Get(holder, name).
    let val = get(it, holder, name, holder)?;
    keep(it, val)?;
    // Step 2. If val is an Object.
    if object_of(it, val).is_some() {
        let mut step = 0;
        // Step 2a-b. Let isArray be ? IsArray(val). For an array, step
        // 2b.i: let len be ? LengthOfArrayLike(val), below 2^32, so every
        // index is an element key; the indices aren't listed (a reviver
        // can make an array 2^32 − 1 long). Otherwise step 2c.i: let keys
        // be ? EnumerableOwnProperties(val, key).
        let (len, keys) = if is_array(it, val) {
            (length_of(it, val)? as u32, Vec::new())
        } else {
            let keys = enumerable_keys(it, val);
            (keys.len() as u32, keys)
        };
        // Steps 2b.ii-iii / 2c.ii.
        for i in 0..len {
            poll(it, &mut step)?;
            let k = keys.get(i as usize).copied().unwrap_or(PropKey::Index(i));
            // Let newElement be ? InternalizeJSONProperty(val, prop,
            // reviver).
            let new_element = internalize(it, val, k, reviver)?;
            if new_element.is_undefined() {
                // Perform ? val.[[Delete]](prop).
                delete(it, val, k)?;
            } else {
                // Perform ? CreateDataProperty(val, prop, newElement).
                let m = it.temps_mark();
                keep(it, new_element)?;
                props::create_data_property(it, val, k, new_element)?;
                it.pop_temps(m);
            }
        }
    }
    // Step 3. Return ? Call(reviver, holder, « name, val »).
    let name_value = key_value(it, name)?;
    keep(it, name_value)?;
    let r = it.call_value(reviver, holder, &[name_value, val]);
    it.pop_temps(mark);
    r
}

/// An open object or array while parsing.
struct Open {
    container: Value,
    array: bool,
    /// The next index of an array.
    index: u32,
    /// The key of the member being parsed, in an object.
    key: PropKey,
    /// The temporaries mark from before the container was kept.
    mark: u32,
}

/// A JSON text parser (ECMA-404, as §25.5.1 requires) over code units.
struct Parser<'a> {
    src: &'a [u16],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u16> {
        self.src.get(self.pos).copied()
    }

    /// Skips JSON whitespace: tab, line feed, carriage return, space.
    fn skip_ws(&mut self) {
        while let Some(0x09 | 0x0A | 0x0D | 0x20) = self.peek() {
            self.pos += 1;
        }
    }

    /// A `SyntaxError` at the current position.
    fn error<T>(&self, it: &mut Interp<'_, '_>) -> Result<T, Thrown> {
        let msg = match self.peek() {
            None => "Unexpected end of JSON input".to_owned(),
            Some(u) => {
                let c = char::from_u32(u32::from(u)).map_or_else(
                    || format!("\\u{u:04x}"),
                    |c| {
                        if c.is_control() {
                            format!("\\u{u:04x}")
                        } else {
                            c.to_string()
                        }
                    },
                );
                format!("Unexpected token '{c}' in JSON at position {}", self.pos)
            }
        };
        Err(it.throw_error(ErrorType::Syntax, &msg))
    }

    /// Consumes `word` (a literal's remaining letters).
    fn expect_word(&mut self, it: &mut Interp<'_, '_>, word: &str) -> Result<(), Thrown> {
        for b in word.bytes() {
            if self.peek() != Some(u16::from(b)) {
                return self.error(it);
            }
            self.pos += 1;
        }
        Ok(())
    }

    /// The whole text: one value with optional whitespace around it.
    fn parse_text(&mut self, it: &mut Interp<'_, '_>) -> Completion {
        let base = it.temps_mark();
        let mut stack: Vec<Open> = Vec::new();
        let mut step = 0;
        'value: loop {
            poll(it, &mut step)?;
            self.skip_ws();
            // A value: a primitive, or an object or array that is empty
            // or gets pushed and continues at its first member.
            let mut v = match self.peek() {
                Some(0x7B) => {
                    // `{`
                    self.pos += 1;
                    let op = Value::object(HeapRef(
                        it.intrinsics.object_prototype.get(it.s.nogc()).offset(),
                    ));
                    let o = props::new_object(it, op)?;
                    let mark = it.temps_mark();
                    keep(it, o)?;
                    self.skip_ws();
                    if self.peek() == Some(0x7D) {
                        self.pos += 1;
                        it.pop_temps(mark);
                        o
                    } else {
                        let key = self.member_key(it)?;
                        stack.push(Open {
                            container: o,
                            array: false,
                            index: 0,
                            key,
                            mark,
                        });
                        continue 'value;
                    }
                }
                Some(0x5B) => {
                    // `[`
                    self.pos += 1;
                    let a = props::create_array(it, &[])?;
                    let mark = it.temps_mark();
                    keep(it, a)?;
                    self.skip_ws();
                    if self.peek() == Some(0x5D) {
                        self.pos += 1;
                        it.pop_temps(mark);
                        a
                    } else {
                        stack.push(Open {
                            container: a,
                            array: true,
                            index: 0,
                            key: PropKey::Index(0),
                            mark,
                        });
                        continue 'value;
                    }
                }
                Some(0x22) => {
                    let s = self.string(it)?;
                    it.make_string(&s)?
                }
                Some(0x2D | 0x30..=0x39) => Value::number(self.number(it)?),
                Some(0x74) => {
                    self.expect_word(it, "true")?;
                    Value::TRUE
                }
                Some(0x66) => {
                    self.expect_word(it, "false")?;
                    Value::FALSE
                }
                Some(0x6E) => {
                    self.expect_word(it, "null")?;
                    Value::NULL
                }
                _ => return self.error(it),
            };
            // Store `v` in the innermost open container; a container that
            // closes becomes the value stored in the next one out. A
            // closed container stays a temporary (from `pending` up) until
            // it has been stored.
            let mut pending: Option<u32> = None;
            loop {
                let Some(top) = stack.last() else {
                    // The top-level value: only whitespace may follow.
                    self.skip_ws();
                    if self.pos != self.src.len() {
                        return self.error(it);
                    }
                    it.pop_temps(base);
                    return Ok(v);
                };
                let key = if top.array {
                    PropKey::Index(top.index)
                } else {
                    top.key
                };
                let container = top.container;
                // CreateDataProperty, keeping `v` reachable while the
                // container grows.
                let m = it.temps_mark();
                keep(it, v)?;
                props::create_data_property_or_throw(it, container, key, v)?;
                it.pop_temps(pending.take().unwrap_or(m));
                self.skip_ws();
                let top = stack.last_mut().expect("still open");
                match self.peek() {
                    Some(0x2C) => {
                        // `,`: the next member.
                        self.pos += 1;
                        if top.array {
                            top.index = match top.index.checked_add(1) {
                                Some(i) if i < elements::MAX_INDEX => i,
                                _ => {
                                    return Err(it.throw_error(
                                        ErrorType::Range,
                                        "the JSON array is too long",
                                    ))
                                }
                            };
                        } else {
                            self.skip_ws();
                            top.key = self.member_key(it)?;
                        }
                        continue 'value;
                    }
                    Some(0x5D) if top.array => {}
                    Some(0x7D) if !top.array => {}
                    _ => return self.error(it),
                }
                // `]` or `}`: the container is complete.
                self.pos += 1;
                let closed = stack.pop().expect("still open");
                v = closed.container;
                pending = Some(closed.mark);
            }
        }
    }

    /// An object member's key and the `:` after it (whitespace before
    /// the key already skipped).
    fn member_key(&mut self, it: &mut Interp<'_, '_>) -> Result<PropKey, Thrown> {
        if self.peek() != Some(0x22) {
            return self.error(it);
        }
        let s = self.string(it)?;
        self.skip_ws();
        if self.peek() != Some(0x3A) {
            return self.error(it);
        }
        self.pos += 1;
        key_of_units(it, &s)
    }

    /// A string literal's code units (at its opening quote).
    fn string(&mut self, it: &mut Interp<'_, '_>) -> Result<Vec<u16>, Thrown> {
        self.pos += 1;
        let mut out = Vec::new();
        loop {
            // The run of characters that need no escape.
            let start = self.pos;
            while let Some(u) = self.peek() {
                if u == 0x22 || u == 0x5C || u < 0x20 {
                    break;
                }
                self.pos += 1;
            }
            out.extend_from_slice(&self.src[start..self.pos]);
            match self.peek() {
                Some(0x22) => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(0x5C) => {
                    self.pos += 1;
                    let u = match self.peek() {
                        Some(0x22) => 0x22,
                        Some(0x5C) => 0x5C,
                        Some(0x2F) => 0x2F,
                        Some(0x62) => 0x08,
                        Some(0x66) => 0x0C,
                        Some(0x6E) => 0x0A,
                        Some(0x72) => 0x0D,
                        Some(0x74) => 0x09,
                        Some(0x75) => {
                            let mut x = 0u16;
                            for _ in 0..4 {
                                self.pos += 1;
                                let d = match self.peek() {
                                    Some(d @ 0x30..=0x39) => d - 0x30,
                                    Some(d @ 0x41..=0x46) => d - 0x41 + 10,
                                    Some(d @ 0x61..=0x66) => d - 0x61 + 10,
                                    _ => return self.error(it),
                                };
                                x = x * 16 + d;
                            }
                            x
                        }
                        _ => return self.error(it),
                    };
                    self.pos += 1;
                    out.push(u);
                }
                // A control character or the end of the text.
                _ => return self.error(it),
            }
        }
    }

    /// A number literal's value (at its `-` or first digit).
    fn number(&mut self, it: &mut Interp<'_, '_>) -> Result<f64, Thrown> {
        let start = self.pos;
        let digits = |p: &mut Self| {
            let s = p.pos;
            while let Some(0x30..=0x39) = p.peek() {
                p.pos += 1;
            }
            p.pos - s
        };
        if self.peek() == Some(0x2D) {
            self.pos += 1;
        }
        // int: `0` or a non-zero digit and more digits.
        match self.peek() {
            Some(0x30) => self.pos += 1,
            Some(0x31..=0x39) => {
                digits(self);
            }
            _ => return self.error(it),
        }
        // frac
        if self.peek() == Some(0x2E) {
            self.pos += 1;
            if digits(self) == 0 {
                return self.error(it);
            }
        }
        // exp
        if let Some(0x45 | 0x65) = self.peek() {
            self.pos += 1;
            if let Some(0x2B | 0x2D) = self.peek() {
                self.pos += 1;
            }
            if digits(self) == 0 {
                return self.error(it);
            }
        }
        // ASCII only, so one byte per unit.
        let text: String = self.src[start..self.pos]
            .iter()
            .map(|&u| char::from(u as u8))
            .collect();
        Ok(number::string_to_number(&text))
    }
}

// ---------------------------------------------------------------------
// JSON.stringify (§25.5.2).

/// A PropertyList: keys and their code units, shared by every level.
type PropertyList = Rc<Vec<(PropKey, Vec<u16>)>>;

/// The JSON Serialization Record (§25.5.2.1), plus the output buffer.
struct Ser {
    replacer: Option<Value>,
    /// PropertyList: keys and their code units.
    property_list: Option<PropertyList>,
    gap: Vec<u16>,
    indent: Vec<u16>,
    stack: Vec<Value>,
    out: Vec<u16>,
}

/// What a wrapper object holds: \[\[NumberData\]\], \[\[StringData\]\]
/// or \[\[BooleanData\]\].
#[derive(PartialEq, Eq)]
enum Wrapped {
    Number,
    String,
    Boolean,
    Other,
}

fn wrapped_kind(it: &Interp<'_, '_>, v: Value) -> Wrapped {
    match super::primitives::wrapped(it, v).map(|p| p.kind()) {
        Some(Kind::Int32(_) | Kind::Double(_)) => Wrapped::Number,
        Some(Kind::String(_)) => Wrapped::String,
        Some(Kind::Bool(_)) => Wrapped::Boolean,
        _ => Wrapped::Other,
    }
}

/// `JSON.stringify(value, replacer, space)` (§25.5.2).
fn stringify(it: &mut Interp<'_, '_>, value: Value, replacer: Value, space: Value) -> Completion {
    let mut ser = Ser {
        replacer: None,
        property_list: None,
        gap: Vec::new(),
        indent: Vec::new(),
        stack: Vec::new(),
        out: Vec::new(),
    };
    // Step 4. If replacer is an Object.
    if object_of(it, replacer).is_some() {
        if is_callable(it, replacer) {
            // Step 4a. Set ReplacerFunction to replacer.
            ser.replacer = Some(replacer);
        } else if is_array(it, replacer) {
            // Step 4b.i-iii. Let len be ? LengthOfArrayLike(replacer).
            let len = length_of(it, replacer)?;
            let mut list: Vec<(PropKey, Vec<u16>)> = Vec::new();
            let mut seen: HashSet<Vec<u16>> = HashSet::new();
            let mut step = 0;
            // Steps 4b.iv-v.
            for k in 0..len as u32 {
                poll(it, &mut step)?;
                // Let v be ? Get(replacer, prop).
                let v = get(it, replacer, PropKey::Index(k), replacer)?;
                // Let item be undefined; a String, a Number, or a String
                // or Number object gives ToString(v).
                let item = match v.kind() {
                    Kind::String(_) | Kind::Int32(_) | Kind::Double(_) => it.text(v),
                    Kind::Object(_)
                        if matches!(wrapped_kind(it, v), Wrapped::Number | Wrapped::String) =>
                    {
                        let m = it.temps_mark();
                        keep(it, v)?;
                        let s = props::to_string(it, v)?;
                        it.pop_temps(m);
                        Some(s)
                    }
                    _ => None,
                };
                // If item is not undefined and not already in the list,
                // append it.
                if let Some(units) = item {
                    if seen.insert(units.clone()) {
                        let key = key_of_units(it, &units)?;
                        list.push((key, units));
                    }
                }
            }
            ser.property_list = Some(Rc::new(list));
        }
    }
    // Step 5. If space is an Object, unwrap a Number or String object.
    let mut space = space;
    if object_of(it, space).is_some() {
        match wrapped_kind(it, space) {
            Wrapped::Number => space = Value::number(super::primitives::to_number(it, space)?),
            Wrapped::String => {
                let s = props::to_string(it, space)?;
                space = it.make_string(&s)?;
            }
            _ => {}
        }
    }
    // Steps 6-8. The gap: up to ten spaces, or the first ten units of a
    // string.
    if space.as_number().is_some() {
        let n = super::primitives::to_integer_or_infinity(it, space)?.min(10.0);
        let count = if n >= 1.0 { n as usize } else { 0 };
        ser.gap = vec![0x20; count];
    } else if space.is_string() {
        let mut s = it.text(space).unwrap_or_default();
        s.truncate(10);
        ser.gap = s;
    }
    // Step 9-10. Let wrapper be OrdinaryObjectCreate(%Object.prototype%)
    // and CreateDataPropertyOrThrow(wrapper, "", value).
    let op = Value::object(HeapRef(
        it.intrinsics.object_prototype.get(it.s.nogc()).offset(),
    ));
    let wrapper = props::new_object(it, op)?;
    keep(it, wrapper)?;
    let empty = PropKey::Name(props::atom(it, "")?);
    props::create_data_property_or_throw(it, wrapper, empty, value)?;
    // Steps 11-12. Return ? SerializeJSONProperty(state, "", wrapper).
    if serialize_property(it, &mut ser, empty, wrapper)? {
        it.make_string(&ser.out)
    } else {
        Ok(Value::UNDEFINED)
    }
}

/// A `RangeError` if the output has grown past the longest string.
fn check_length(it: &mut Interp<'_, '_>, ser: &Ser) -> Result<(), Thrown> {
    if ser.out.len() > MAX_STRING_UNITS {
        Err(it.throw_error(ErrorType::Range, "the JSON text is too long"))
    } else {
        Ok(())
    }
}

/// SerializeJSONProperty(state, `key`, `holder`) (§25.5.2.2), appending
/// to the output: `false` for undefined (nothing appended). `holder`
/// must be reachable.
fn serialize_property(
    it: &mut Interp<'_, '_>,
    ser: &mut Ser,
    key: PropKey,
    holder: Value,
) -> Result<bool, Thrown> {
    let mark = it.temps_mark();
    // Step 1. Let value be ? Get(holder, key).
    let mut value = get(it, holder, key, holder)?;
    keep(it, value)?;
    // The key as a string, made only if a function needs it.
    let mut key_string: Option<Value> = None;
    // Step 2. If value is an Object (there is no BigInt).
    if object_of(it, value).is_some() {
        // Step 2a. Let toJSON be ? GetV(value, "toJSON").
        let to_json = match it.find_atom(&TO_JSON) {
            Some(a) => {
                let k = PropKey::Name(a.offset());
                get(it, value, k, value)?
            }
            None => Value::UNDEFINED,
        };
        // Step 2b. If IsCallable(toJSON), set value to ? Call(toJSON,
        // value, « key »).
        if is_callable(it, to_json) {
            keep(it, to_json)?;
            let k = key_value(it, key)?;
            keep(it, k)?;
            key_string = Some(k);
            value = it.call_value(to_json, value, &[k])?;
            keep(it, value)?;
        }
    }
    // Step 3. If ReplacerFunction is not undefined, set value to
    // ? Call(ReplacerFunction, holder, « key, value »).
    if let Some(f) = ser.replacer {
        let k = match key_string {
            Some(k) => k,
            None => {
                let k = key_value(it, key)?;
                keep(it, k)?;
                k
            }
        };
        value = it.call_value(f, holder, &[k, value])?;
        keep(it, value)?;
    }
    // Step 4. If value is an Object, unwrap a Number, String or Boolean
    // object.
    if object_of(it, value).is_some() {
        match wrapped_kind(it, value) {
            Wrapped::Number => value = Value::number(super::primitives::to_number(it, value)?),
            Wrapped::String => {
                let s = props::to_string(it, value)?;
                quote_value(it, ser, &s)?;
                it.pop_temps(mark);
                check_length(it, ser)?;
                return Ok(true);
            }
            Wrapped::Boolean => {
                value = super::primitives::wrapped(it, value).unwrap_or(Value::UNDEFINED);
            }
            Wrapped::Other => {}
        }
    }
    let done = match value.kind() {
        // Steps 5-7.
        Kind::Null => {
            ser.out.extend("null".encode_utf16());
            true
        }
        Kind::Bool(true) => {
            ser.out.extend("true".encode_utf16());
            true
        }
        Kind::Bool(false) => {
            ser.out.extend("false".encode_utf16());
            true
        }
        // Step 8. QuoteJSONString(value).
        Kind::String(_) => {
            let s = it.text(value).unwrap_or_default();
            quote_value(it, ser, &s)?;
            true
        }
        // Step 9. A finite number gives ToString(value), others "null".
        Kind::Int32(i) => {
            ser.out.extend(i.to_string().encode_utf16());
            true
        }
        Kind::Double(d) => {
            if d.is_finite() {
                ser.out.extend(number::to_js_string(d).encode_utf16());
            } else {
                ser.out.extend("null".encode_utf16());
            }
            true
        }
        // Step 11. An object that isn't callable.
        Kind::Object(_) if !is_callable(it, value) => {
            if is_array(it, value) {
                nested(it, |it| serialize_array(it, ser, value))?;
            } else {
                nested(it, |it| serialize_object(it, ser, value))?;
            }
            true
        }
        // Step 12. Return undefined (functions, symbols, undefined).
        _ => false,
    };
    it.pop_temps(mark);
    check_length(it, ser)?;
    Ok(done)
}

/// "toJSON" as code units.
const TO_JSON: [u16; 6] = [0x74, 0x6F, 0x4A, 0x53, 0x4F, 0x4E];

/// Step 1 of SerializeJSONObject and SerializeJSONArray: a cycle is a
/// `TypeError`; else `value` goes on the stack.
fn enter(it: &mut Interp<'_, '_>, ser: &mut Ser, value: Value) -> Result<(), Thrown> {
    if ser.stack.contains(&value) {
        return Err(it.throw_error(
            ErrorType::Type,
            "cannot convert a circular structure to JSON",
        ));
    }
    ser.stack.push(value);
    Ok(())
}

/// A line break and the current indent, between members when there is a
/// gap.
fn newline_indent(ser: &mut Ser) {
    ser.out.push(0x0A);
    ser.out.extend_from_slice(&ser.indent);
}

/// SerializeJSONObject(state, `value`) (§25.5.2.5). `value` must be
/// reachable.
fn serialize_object(it: &mut Interp<'_, '_>, ser: &mut Ser, value: Value) -> Result<(), Thrown> {
    // Steps 1-2.
    enter(it, ser, value)?;
    // Steps 3-4. Let stepback be indent; indent += gap.
    let stepback = ser.indent.len();
    let gap = ser.gap.clone();
    ser.indent.extend_from_slice(&gap);
    // Step 5. K: the PropertyList, or EnumerableOwnProperties(value, key).
    let list = ser.property_list.clone();
    let keys: Vec<(PropKey, Option<&[u16]>)> = match &list {
        Some(list) => list.iter().map(|(k, u)| (*k, Some(&u[..]))).collect(),
        None => enumerable_keys(it, value)
            .into_iter()
            .map(|k| (k, None))
            .collect(),
    };
    // Steps 6-8. Each member: QuoteJSONString(P), ":", a space if there
    // is a gap, then the value; cut off again if it was undefined.
    ser.out.push(0x7B);
    let mut any = false;
    let mut step = 0;
    for (k, units) in keys {
        poll(it, &mut step)?;
        let start = ser.out.len();
        if any {
            ser.out.push(0x2C);
        }
        if !ser.gap.is_empty() {
            newline_indent(ser);
        }
        match units {
            Some(u) => quote(&mut ser.out, u),
            None => quote(&mut ser.out, &key_units(it, k)),
        }
        ser.out.push(0x3A);
        if !ser.gap.is_empty() {
            ser.out.push(0x20);
        }
        if serialize_property(it, ser, k, value)? {
            any = true;
        } else {
            ser.out.truncate(start);
        }
    }
    // Steps 9-10. "{}" when empty; otherwise the closing brace, on its
    // own line at stepback when there is a gap.
    ser.indent.truncate(stepback);
    if any && !ser.gap.is_empty() {
        newline_indent(ser);
    }
    ser.out.push(0x7D);
    // Steps 11-12.
    ser.stack.pop();
    Ok(())
}

/// SerializeJSONArray(state, `value`) (§25.5.2.6). `value` must be
/// reachable.
fn serialize_array(it: &mut Interp<'_, '_>, ser: &mut Ser, value: Value) -> Result<(), Thrown> {
    // Steps 1-2.
    enter(it, ser, value)?;
    // Steps 3-4.
    let stepback = ser.indent.len();
    let gap = ser.gap.clone();
    ser.indent.extend_from_slice(&gap);
    // Step 6. Let len be ? LengthOfArrayLike(value); below 2^32 for an
    // array.
    let len = length_of(it, value)? as u32;
    // Steps 7-8. Each element, "null" for undefined.
    ser.out.push(0x5B);
    let mut step = 0;
    for index in 0..len {
        poll(it, &mut step)?;
        if index > 0 {
            ser.out.push(0x2C);
        }
        if !ser.gap.is_empty() {
            newline_indent(ser);
        }
        if !serialize_property(it, ser, PropKey::Index(index), value)? {
            ser.out.extend("null".encode_utf16());
        }
    }
    // Steps 9-10.
    ser.indent.truncate(stepback);
    if len > 0 && !ser.gap.is_empty() {
        newline_indent(ser);
    }
    ser.out.push(0x5D);
    // Steps 11-12.
    ser.stack.pop();
    Ok(())
}

/// The code units of string key `k`.
fn key_units(it: &Interp<'_, '_>, k: PropKey) -> Vec<u16> {
    match k {
        PropKey::Index(i) => i.to_string().encode_utf16().collect(),
        PropKey::Name(a) | PropKey::Symbol(a) => {
            it.text(Value::string(HeapRef(a))).unwrap_or_default()
        }
    }
}

/// QuoteJSONString(`s`) appended to the output, or a `RangeError` first
/// if the result would pass the longest string (a cheap rope can stand
/// for a long string: its quoted form is measured before it is built).
fn quote_value(it: &mut Interp<'_, '_>, ser: &mut Ser, s: &[u16]) -> Result<(), Thrown> {
    let quoted: usize = 2 + s
        .iter()
        .map(|&u| match u {
            0x08 | 0x09 | 0x0A | 0x0C | 0x0D | 0x22 | 0x5C => 2,
            0..=0x1F => 6,
            // Lone surrogates may take six units each; an upper bound.
            0xD800..=0xDFFF => 6,
            _ => 1,
        })
        .sum::<usize>();
    if ser.out.len().saturating_add(quoted) > MAX_STRING_UNITS {
        return Err(it.throw_error(ErrorType::Range, "the JSON text is too long"));
    }
    quote(&mut ser.out, s);
    Ok(())
}

/// QuoteJSONString(`s`) (§25.5.2.3), appended to `out`.
fn quote(out: &mut Vec<u16>, s: &[u16]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.reserve(s.len() + 2);
    out.push(0x22);
    let mut i = 0;
    while i < s.len() {
        let u = s[i];
        let escape = match u {
            0x08 => Some(0x62),
            0x09 => Some(0x74),
            0x0A => Some(0x6E),
            0x0C => Some(0x66),
            0x0D => Some(0x72),
            0x22 => Some(0x22),
            0x5C => Some(0x5C),
            _ => None,
        };
        if let Some(e) = escape {
            out.push(0x5C);
            out.push(e);
            i += 1;
            continue;
        }
        let lone = match u {
            // A leading surrogate needs a trailing one right after it.
            0xD800..=0xDBFF => match s.get(i + 1) {
                Some(&t) if (0xDC00..=0xDFFF).contains(&t) => {
                    out.push(u);
                    out.push(t);
                    i += 2;
                    continue;
                }
                _ => true,
            },
            0xDC00..=0xDFFF => true,
            _ => u < 0x20,
        };
        if lone {
            // UnicodeEscape(C): \u and four lowercase hex digits.
            out.extend_from_slice(&[0x5C, 0x75]);
            for shift in [12, 8, 4, 0] {
                out.push(u16::from(HEX[usize::from((u >> shift) & 0xF)]));
            }
        } else {
            out.push(u);
        }
        i += 1;
    }
    out.push(0x22);
}

#[cfg(test)]
mod tests {
    use super::quote;

    fn q(s: &str) -> String {
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut out = Vec::new();
        quote(&mut out, &units);
        String::from_utf16(&out).unwrap()
    }

    #[test]
    fn quote_escapes_as_the_spec_table_says() {
        assert_eq!(q("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(q("\u{8}\t\n\u{c}\r"), "\"\\b\\t\\n\\f\\r\"");
        assert_eq!(q("\u{1}\u{1f}/"), "\"\\u0001\\u001f/\"");
        assert_eq!(q("😀é"), "\"😀é\"");
    }

    #[test]
    fn quote_escapes_lone_surrogates() {
        let mut out = Vec::new();
        quote(&mut out, &[0xD800, 0x61, 0xDC00, 0xD83D, 0xDE00, 0xDBFF]);
        assert_eq!(
            String::from_utf16(&out).unwrap(),
            "\"\\ud800a\\udc00😀\\udbff\""
        );
    }
}
