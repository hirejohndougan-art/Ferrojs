//! Element stores with attributes against a plain Rust model (side
//! task). `object_model` covers plain elements; this target covers what
//! it leaves out: elements defined with partial data descriptors
//! (\[\[DefineOwnProperty\]\], ValidateAndApplyPropertyDescriptor), sealing
//! and freezing (`elements::set_integrity`), a non-writable `length`,
//! `grow_length`, inherited non-writable elements refusing a \[\[Set\]\],
//! String objects' frozen dense stores (`init_string_elements`), and the
//! `next_index` / `prev_index` / `entries` / `get_own_property` readers
//! the array built-ins use.
//!
//! Each operation's result must match the model, which follows the spec
//! text (OrdinarySet, ValidateAndApplyPropertyDescriptor, the Array exotic
//! \[\[DefineOwnProperty\]\], ArraySetLength, OrdinaryDelete) rather than
//! the store's layout. Indices are small, near a dense store's edge, at
//! the dense limit or at the largest array index, so stores grow, turn
//! sparse and shrink. Values include strings that are SameValue only by
//! content (two cells per text, one-unit strings next to a String
//! object's) and fresh strings rooted only through the store, so a missed
//! tracer edge frees them. After every collection, and at the end, every
//! object's elements, attributes, length and extensibility must match.
//! Running out of heap ends the input; any other failure is a bug.
#![no_main]

use std::collections::BTreeMap;

use arbitrary::{Result as ArbResult, Unstructured};
use ferrojs_core::gc::{CxOptions, Root, Scope};
use ferrojs_core::heap::HeapOptions;
use ferrojs_core::{AllocError, NoGc};
use ferrojs_value::{Kind, Value};
use ferrojs_vm::object;
use ferrojs_vm::shape::Attrs;
use ferrojs_vm::{
    elements, string, Descriptor, JsString, Object, RootedValue, Tables, Vm, VmOptions,
};
use libfuzzer_sys::fuzz_target;

/// At most this many objects.
const MAX_OBJECTS: usize = 6;
/// String texts; each has two cells.
const TEXTS: usize = 2;
/// At most this many operations per input.
const MAX_OPS: usize = 300;
/// The code units String objects and one-unit strings are made of: Latin-1
/// (shared atoms) and not (fresh cells).
const UNITS: [u16; 4] = [0x61, 0x62, 0xE9, 0x4E00];

#[derive(Clone, Copy, PartialEq, Debug)]
enum MVal {
    Undef,
    Int(i32),
    Nan,
    NegZero,
    Obj(usize),
    /// A heap string: its text (index into the texts).
    Str(usize),
    /// A one-unit string, made fresh when handed over.
    Unit(u16),
    /// A string made for one store and rooted by nothing but the heap
    /// afterwards; numbered when used (decoded as 0).
    Fresh(usize),
}

/// A value as handed to the engine: strings also pick a cell.
#[derive(Clone, Copy, Debug)]
struct Pick {
    v: MVal,
    cell: usize,
}

/// An element in the model.
#[derive(Clone, Copy, PartialEq, Debug)]
struct MElem {
    v: MVal,
    w: bool,
    e: bool,
    c: bool,
}

impl MElem {
    fn plain(v: MVal) -> MElem {
        MElem {
            v,
            w: true,
            e: true,
            c: true,
        }
    }

    fn attrs(self) -> Attrs {
        let bit = |on: bool, a: Attrs| if on { a.0 } else { 0 };
        Attrs(
            bit(self.w, Attrs::WRITABLE)
                | bit(self.e, Attrs::ENUMERABLE)
                | bit(self.c, Attrs::CONFIGURABLE),
        )
    }
}

/// A data or generic descriptor (elements have no accessors).
#[derive(Clone, Copy, Default, Debug)]
struct MDesc {
    value: Option<Pick>,
    writable: Option<bool>,
    enumerable: Option<bool>,
    configurable: Option<bool>,
}

struct MObj {
    proto: Option<usize>,
    array: bool,
    extensible: bool,
    elems: BTreeMap<u32, MElem>,
    length: u32,
    length_writable: bool,
}

impl MObj {
    fn new(proto: Option<usize>, array: bool) -> MObj {
        MObj {
            proto,
            array,
            extensible: true,
            elems: BTreeMap::new(),
            length: 0,
            length_writable: true,
        }
    }

    /// The Array exotic \[\[DefineOwnProperty\]\] check for a new index
    /// at or past the length.
    fn length_refuses(&self, index: u32) -> bool {
        self.array && index >= self.length && !self.length_writable
    }

    fn grow_to(&mut self, index: u32) {
        if self.array && index >= self.length {
            self.length = index + 1;
        }
    }
}

/// Element \[\[Get\]\]: own, then up the chain.
fn model_get(m: &[MObj], mut o: usize, index: u32) -> MVal {
    loop {
        if let Some(e) = m[o].elems.get(&index) {
            return e.v;
        }
        match m[o].proto {
            Some(p) => o = p,
            None => return MVal::Undef,
        }
    }
}

/// OrdinarySet (§10.1.9.2) for an index with the object as receiver,
/// every element being a data property.
fn model_set(m: &mut [MObj], o: usize, index: u32, v: MVal) -> bool {
    if index > elements::MAX_INDEX {
        return false;
    }
    // OrdinarySetWithOwnDescriptor: the own element, or the first one up
    // the chain, decides whether a write is allowed at all.
    let mut cur = Some(o);
    while let Some(c) = cur {
        if let Some(e) = m[c].elems.get(&index) {
            if !e.w {
                return false;
            }
            if c == o {
                m[o].elems.get_mut(&index).expect("found above").v = v;
                return true;
            }
            break;
        }
        cur = m[c].proto;
    }
    // CreateDataProperty on the receiver.
    let obj = &mut m[o];
    if !obj.extensible || obj.length_refuses(index) {
        return false;
    }
    obj.elems.insert(index, MElem::plain(v));
    obj.grow_to(index);
    true
}

/// ValidateAndApplyPropertyDescriptor (§10.1.6.3) for data and generic
/// descriptors, behind the Array exotic \[\[DefineOwnProperty\]\]
/// (§10.4.2.1) length check. SameValue on the model's values is equality
/// (strings by text).
fn model_define(o: &mut MObj, index: u32, d: MDesc) -> bool {
    if index > elements::MAX_INDEX {
        return false;
    }
    let value = d.value.map(|p| p.v);
    let Some(&cur) = o.elems.get(&index) else {
        if !o.extensible || o.length_refuses(index) {
            return false;
        }
        o.elems.insert(
            index,
            MElem {
                v: value.unwrap_or(MVal::Undef),
                w: d.writable.unwrap_or(false),
                e: d.enumerable.unwrap_or(false),
                c: d.configurable.unwrap_or(false),
            },
        );
        o.grow_to(index);
        return true;
    };
    if !cur.c {
        if d.configurable == Some(true) || d.enumerable.is_some_and(|e| e != cur.e) {
            return false;
        }
        if !cur.w && (d.writable == Some(true) || value.is_some_and(|v| v != cur.v)) {
            return false;
        }
    }
    o.elems.insert(
        index,
        MElem {
            v: value.unwrap_or(cur.v),
            w: d.writable.unwrap_or(cur.w),
            e: d.enumerable.unwrap_or(cur.e),
            c: d.configurable.unwrap_or(cur.c),
        },
    );
    true
}

/// OrdinaryDelete (§10.1.10.1) for an index.
fn model_delete(o: &mut MObj, index: u32) -> bool {
    match o.elems.get(&index) {
        Some(e) if !e.c => false,
        _ => {
            o.elems.remove(&index);
            true
        }
    }
}

/// ArraySetLength (§10.4.2.4) steps 12-19 for a plain new length.
fn model_set_length(o: &mut MObj, len: u32) -> bool {
    if !o.array {
        return false;
    }
    if len == o.length {
        return true;
    }
    if !o.length_writable {
        return false;
    }
    // Step 17: delete from the top down, stopping at a non-configurable
    // element.
    let stop = o
        .elems
        .range(len..)
        .rev()
        .find(|(_, e)| !e.c)
        .map(|(&i, _)| i);
    let new_len = stop.map_or(len, |i| i + 1);
    o.elems.retain(|&i, _| i < new_len);
    o.length = new_len;
    stop.is_none()
}

/// The engine side: rooted objects and string cells.
struct World<'s> {
    objs: Vec<Root<'s, Object>>,
    strs: Vec<[Root<'s, JsString>; 2]>,
}

impl World<'_> {
    /// The value to store, rooted in scope `s` (a fresh string is
    /// allocated there, so it is unrooted once `s` closes).
    fn rooted<'i>(&self, s: &mut Scope<'i>, p: Pick) -> Result<RootedValue<'i>, AllocError> {
        Ok(match p.v {
            MVal::Undef => RootedValue::Primitive(Value::UNDEFINED),
            MVal::Int(i) => RootedValue::Primitive(Value::from_i32(i)),
            MVal::Nan => RootedValue::Primitive(Value::number(f64::NAN)),
            MVal::NegZero => RootedValue::Primitive(Value::number(-0.0)),
            MVal::Obj(i) => {
                let g = self.objs[i].get(s.nogc());
                RootedValue::Object(s.root(g))
            }
            MVal::Str(t) => {
                let g = self.strs[t][p.cell].get(s.nogc());
                RootedValue::String(s.root(g))
            }
            MVal::Unit(u) => {
                let g = string::alloc_units(s, &[u])?.bind(s.nogc());
                RootedValue::String(s.root(g))
            }
            MVal::Fresh(n) => {
                let g = string::alloc_str(s, &fresh_text(n))?.bind(s.nogc());
                RootedValue::String(s.root(g))
            }
        })
    }

    /// The model value a heap value stands for.
    fn model_of(&self, nogc: NoGc<'_>, v: Value) -> MVal {
        if v.is_undefined() {
            return MVal::Undef;
        }
        if let Some(n) = v.as_number() {
            if n.is_nan() {
                return MVal::Nan;
            }
            if n == 0.0 && n.is_sign_negative() {
                return MVal::NegZero;
            }
            assert_eq!(n.fract(), 0.0, "only integers are stored: {n}");
            return MVal::Int(n as i32);
        }
        match v.kind() {
            Kind::Object(r) => {
                let i = self
                    .objs
                    .iter()
                    .position(|o| o.get(nogc).offset() == r.0)
                    .unwrap_or_else(|| panic!("object {:#x} is none of ours", r.0));
                MVal::Obj(i)
            }
            Kind::String(r) => {
                let g: ferrojs_core::Gc<'_, JsString> = nogc.handle(r.0).expect("live string");
                let units = string::units(nogc, g);
                if let [u] = units[..] {
                    assert!(UNITS.contains(&u), "one-unit string {u:#x} is none of ours");
                    return MVal::Unit(u);
                }
                let text = string::to_rust(nogc, g);
                if let Some(n) = text.strip_prefix("fresh-") {
                    return MVal::Fresh(n.parse().expect("a fresh string's number"));
                }
                let t = (0..self.strs.len())
                    .find(|&t| text == text_of(t))
                    .unwrap_or_else(|| panic!("string {text:?} is none of ours"));
                MVal::Str(t)
            }
            other => panic!("unexpected value kind {other:?}"),
        }
    }
}

fn text_of(t: usize) -> String {
    format!("text-{t}")
}

fn fresh_text(n: usize) -> String {
    format!("fresh-{n}")
}

/// One decoded operation.
#[derive(Debug)]
enum Op {
    NewObject {
        proto: Option<u8>,
    },
    NewArray {
        proto: Option<u8>,
        cap: u32,
    },
    /// A String object's index properties for these units.
    NewString {
        proto: Option<u8>,
        units: Vec<u16>,
    },
    Get {
        o: u8,
        i: u32,
    },
    GetOwn {
        o: u8,
        i: u32,
    },
    Set {
        o: u8,
        i: u32,
        v: Pick,
    },
    /// Many plain sets from `from` upwards: fills dense stores.
    Fill {
        o: u8,
        from: u32,
        count: u32,
    },
    Define {
        o: u8,
        i: u32,
        d: MDesc,
    },
    Delete {
        o: u8,
        i: u32,
    },
    SetLength {
        o: u8,
        len: u32,
    },
    GrowLength {
        o: u8,
        count: u32,
    },
    LengthReadonly {
        o: u8,
    },
    PreventExtensions {
        o: u8,
    },
    Integrity {
        o: u8,
        freeze: bool,
    },
    Next {
        o: u8,
        from: u32,
        to: u32,
    },
    Prev {
        o: u8,
        from: u32,
        upto: u32,
    },
    Collect,
}

fn pick(u: &mut Unstructured<'_>) -> ArbResult<Pick> {
    let v = match u.int_in_range(0..=9u8)? {
        0 => MVal::Undef,
        1 => MVal::Nan,
        2 => MVal::NegZero,
        3 => MVal::Obj(usize::from(u.int_in_range(0..=MAX_OBJECTS as u8 - 1)?)),
        4 => MVal::Str(usize::from(u.int_in_range(0..=TEXTS as u8 - 1)?)),
        5 => MVal::Unit(*u.choose(&UNITS)?),
        6 => MVal::Fresh(0),
        _ => MVal::Int(i32::from(u.int_in_range(-1..=2i8)?)),
    };
    Ok(Pick {
        v,
        cell: usize::from(u.arbitrary::<bool>()?),
    })
}

/// An element index: small, near a dense store's edge, at the dense
/// limit, or at the top of the index range.
fn index(u: &mut Unstructured<'_>) -> ArbResult<u32> {
    Ok(match u.int_in_range(0..=7u8)? {
        0..=3 => u32::from(u.int_in_range(0..=11u8)?),
        4 => u32::from(u.int_in_range(12..=40u8)?),
        5 => *u.choose(&[64, 100, 1000])?,
        6 => *u.choose(&[(1 << 20) - 1, 1 << 20, (1 << 20) + 1])?,
        _ => *u.choose(&[elements::MAX_INDEX - 1, elements::MAX_INDEX, u32::MAX])?,
    })
}

fn opt_bool(u: &mut Unstructured<'_>) -> ArbResult<Option<bool>> {
    Ok(match u.int_in_range(0..=2u8)? {
        0 => None,
        1 => Some(false),
        _ => Some(true),
    })
}

fn op(u: &mut Unstructured<'_>) -> ArbResult<Op> {
    let o = |u: &mut Unstructured<'_>| u.int_in_range(0..=MAX_OBJECTS as u8 - 1);
    let proto = |u: &mut Unstructured<'_>| -> ArbResult<Option<u8>> {
        Ok(if u.arbitrary::<bool>()? {
            Some(u.int_in_range(0..=MAX_OBJECTS as u8 - 1)?)
        } else {
            None
        })
    };
    Ok(match u.int_in_range(0..=24u8)? {
        0 => Op::NewObject { proto: proto(u)? },
        1 => Op::NewArray {
            proto: proto(u)?,
            cap: *u.choose(&[0, 1, 4, 16])?,
        },
        2 => {
            let proto = proto(u)?;
            let n = u.int_in_range(0..=6u8)?;
            let units = (0..n)
                .map(|_| u.choose(&UNITS).copied())
                .collect::<ArbResult<_>>()?;
            Op::NewString { proto, units }
        }
        3 => Op::Get {
            o: o(u)?,
            i: index(u)?,
        },
        4 => Op::GetOwn {
            o: o(u)?,
            i: index(u)?,
        },
        5..=7 => Op::Set {
            o: o(u)?,
            i: index(u)?,
            v: pick(u)?,
        },
        8 => Op::Fill {
            o: o(u)?,
            from: u32::from(u.int_in_range(0..=20u8)?),
            count: u32::from(u.int_in_range(1..=40u8)?),
        },
        9..=12 => {
            let (o, i) = (o(u)?, index(u)?);
            // Data or generic.
            let mut d = MDesc {
                enumerable: opt_bool(u)?,
                configurable: opt_bool(u)?,
                ..MDesc::default()
            };
            if u.arbitrary::<bool>()? {
                d.value = if u.arbitrary::<bool>()? {
                    Some(pick(u)?)
                } else {
                    None
                };
                d.writable = opt_bool(u)?;
            }
            Op::Define { o, i, d }
        }
        13 | 14 => Op::Delete {
            o: o(u)?,
            i: index(u)?,
        },
        15 => Op::SetLength {
            o: o(u)?,
            len: if u.arbitrary::<bool>()? {
                index(u)?
            } else {
                u32::MAX
            },
        },
        16 => Op::GrowLength {
            o: o(u)?,
            count: *u.choose(&[0, 1, 3, 50, u32::MAX - 1, u32::MAX])?,
        },
        17 => Op::LengthReadonly { o: o(u)? },
        18 => Op::PreventExtensions { o: o(u)? },
        19 => Op::Integrity {
            o: o(u)?,
            freeze: u.arbitrary()?,
        },
        20 | 21 => Op::Next {
            o: o(u)?,
            from: index(u)?,
            to: index(u)?,
        },
        22 | 23 => Op::Prev {
            o: o(u)?,
            from: index(u)?,
            upto: index(u)?,
        },
        _ => Op::Collect,
    })
}

/// Checks every object's elements against the model.
fn check_all(nogc: NoGc<'_>, w: &World<'_>, model: &[MObj]) {
    for (n, (o, m)) in w.objs.iter().zip(model).enumerate() {
        let obj = o.get(nogc);
        assert_eq!(
            elements::is_array(nogc, obj),
            m.array,
            "object {n} is an array"
        );
        assert_eq!(
            elements::length(nogc, obj),
            m.length,
            "length of object {n}"
        );
        if m.array {
            assert_eq!(
                elements::length_writable(nogc, obj),
                m.length_writable,
                "length of object {n} writable"
            );
        }
        assert_eq!(
            object::is_extensible(nogc, obj),
            m.extensible,
            "extensibility of object {n}"
        );
        let want: Vec<u32> = m.elems.keys().copied().collect();
        assert_eq!(
            elements::keys(nogc, obj),
            want,
            "element keys of object {n}"
        );
        let got: Vec<(u32, MVal, Attrs)> = elements::entries(nogc, obj)
            .into_iter()
            .map(|(i, v, a)| (i, w.model_of(nogc, v), a))
            .collect();
        let want: Vec<(u32, MVal, Attrs)> =
            m.elems.iter().map(|(&i, e)| (i, e.v, e.attrs())).collect();
        assert_eq!(got, want, "entries of object {n}");
        for (&i, e) in &m.elems {
            let (v, a) = elements::get_own_property(nogc, obj, i).expect("an element in the model");
            assert_eq!(
                (w.model_of(nogc, v), a),
                (e.v, e.attrs()),
                "object {n} element {i}"
            );
        }
    }
}

fn run(s: &mut Scope<'_>, t: &mut Tables, u: &mut Unstructured<'_>) -> Result<(), AllocError> {
    let mut w = World {
        objs: Vec::new(),
        strs: Vec::new(),
    };
    for t in 0..TEXTS {
        let mut cell = || -> Result<Root<'_, JsString>, AllocError> {
            let c = string::alloc_str(s, &text_of(t))?.bind(s.nogc());
            Ok(s.root(c))
        };
        let pair = [cell()?, cell()?];
        w.strs.push(pair);
    }
    // Object 0 always exists (an array), so values can name it.
    let first = elements::new_array(s, t, None)?.bind(s.nogc());
    w.objs.push(s.root(first));
    let mut model = vec![MObj::new(None, true)];

    let mut fresh = 0usize;
    for _ in 0..MAX_OPS {
        let Ok(op) = op(u) else { break };
        let n = w.objs.len();
        // Object indices wrap onto the objects there are; a value naming
        // an object that doesn't exist yet names object 0. Fresh strings
        // get their numbers here.
        let mut fix = |p: Pick| match p.v {
            MVal::Obj(i) if i >= n => Pick {
                v: MVal::Obj(0),
                ..p
            },
            MVal::Fresh(_) => {
                fresh += 1;
                Pick {
                    v: MVal::Fresh(fresh),
                    ..p
                }
            }
            _ => p,
        };
        let at = |o: u8| usize::from(o) % n;
        match op {
            Op::NewObject { proto } if n < MAX_OBJECTS => {
                let proto = proto.map(at);
                let o = object::new_object(s, t, proto.map(|p| w.objs[p]), object::DEFAULT_INLINE)?
                    .bind(s.nogc());
                w.objs.push(s.root(o));
                model.push(MObj::new(proto, false));
            }
            Op::NewArray { proto, cap } if n < MAX_OBJECTS => {
                let proto = proto.map(at);
                let o =
                    elements::new_array_with(s, t, proto.map(|p| w.objs[p]), cap)?.bind(s.nogc());
                w.objs.push(s.root(o));
                model.push(MObj::new(proto, true));
            }
            Op::NewString { proto, units } if n < MAX_OBJECTS => {
                let proto = proto.map(at);
                let o = object::new_object(s, t, proto.map(|p| w.objs[p]), object::DEFAULT_INLINE)?
                    .bind(s.nogc());
                let o = s.root(o);
                elements::init_string_elements(s, t, o, &units)?;
                w.objs.push(o);
                let mut m = MObj::new(proto, false);
                for (i, &unit) in units.iter().enumerate() {
                    let e = MElem {
                        v: MVal::Unit(unit),
                        w: false,
                        e: true,
                        c: false,
                    };
                    m.elems.insert(i as u32, e);
                }
                model.push(m);
            }
            Op::NewObject { .. } | Op::NewArray { .. } | Op::NewString { .. } => {}
            Op::Get { o, i } => {
                let o = at(o);
                let nogc = s.nogc();
                let got = w.model_of(nogc, elements::get(nogc, w.objs[o].get(nogc), i));
                assert_eq!(got, model_get(&model, o, i), "get object {o} element {i}");
            }
            Op::GetOwn { o, i } => {
                let o = at(o);
                let nogc = s.nogc();
                let got = elements::get_own_property(nogc, w.objs[o].get(nogc), i)
                    .map(|(v, a)| (w.model_of(nogc, v), a));
                let want = model[o].elems.get(&i).map(|e| (e.v, e.attrs()));
                assert_eq!(got, want, "own element {i} of object {o}");
            }
            Op::Set { o, i, v } => {
                let (o, v) = (at(o), fix(v));
                let got = s.scope(|sc| {
                    let v = w.rooted(sc, v)?;
                    elements::set(sc, w.objs[o], i, v)
                })?;
                assert_eq!(
                    got,
                    model_set(&mut model, o, i, v.v),
                    "set object {o} element {i} to {v:?}"
                );
            }
            Op::Fill { o, from, count } => {
                let o = at(o);
                for i in from..from + count {
                    let v = Pick {
                        v: MVal::Int((i % 3) as i32),
                        cell: 0,
                    };
                    let v_ = w.rooted(s, v)?;
                    let got = elements::set(s, w.objs[o], i, v_)?;
                    assert_eq!(
                        got,
                        model_set(&mut model, o, i, v.v),
                        "fill object {o} element {i}"
                    );
                }
            }
            Op::Define { o, i, d } => {
                let o = at(o);
                let d = MDesc {
                    value: d.value.map(&mut fix),
                    ..d
                };
                let got = s.scope(|sc| {
                    let desc = Descriptor {
                        value: d.value.map(|p| w.rooted(sc, p)).transpose()?,
                        writable: d.writable,
                        get: None,
                        set: None,
                        enumerable: d.enumerable,
                        configurable: d.configurable,
                    };
                    elements::define_property(sc, w.objs[o], i, desc)
                })?;
                let want = model_define(&mut model[o], i, d);
                assert_eq!(got, want, "define object {o} element {i} with {d:?}");
            }
            Op::Delete { o, i } => {
                let o = at(o);
                let nogc = s.nogc();
                let got = elements::delete(nogc, w.objs[o].get(nogc), i);
                assert_eq!(
                    got,
                    model_delete(&mut model[o], i),
                    "delete object {o} element {i}"
                );
            }
            Op::SetLength { o, len } => {
                let o = at(o);
                let got = elements::set_length(s, w.objs[o], len)?;
                assert_eq!(
                    got,
                    model_set_length(&mut model[o], len),
                    "set length of object {o} to {len}"
                );
            }
            Op::GrowLength { o, count } => {
                let o = at(o);
                let nogc = s.nogc();
                let got = elements::grow_length(nogc, w.objs[o].get(nogc), count);
                let m = &mut model[o];
                let want = match m.length.checked_add(count) {
                    Some(len) if m.array && m.length_writable => {
                        m.length = len;
                        true
                    }
                    _ => false,
                };
                assert_eq!(got, want, "grow length of object {o} by {count}");
            }
            Op::LengthReadonly { o } => {
                // Only arrays have a `length` to make read-only.
                let o = at(o);
                if model[o].array {
                    let nogc = s.nogc();
                    elements::set_length_readonly(nogc, w.objs[o].get(nogc));
                    model[o].length_writable = false;
                }
            }
            Op::PreventExtensions { o } => {
                let o = at(o);
                object::prevent_extensions(s, w.objs[o])?;
                model[o].extensible = false;
            }
            Op::Integrity { o, freeze } => {
                // SetIntegrityLevel's order: no new elements first, then
                // every element's attributes; a frozen array's `length`
                // goes read-only with the rest of its named properties.
                let o = at(o);
                object::prevent_extensions(s, w.objs[o])?;
                elements::set_integrity(s, w.objs[o], freeze)?;
                let m = &mut model[o];
                m.extensible = false;
                for e in m.elems.values_mut() {
                    e.c = false;
                    if freeze {
                        e.w = false;
                    }
                }
                if freeze && m.array {
                    let nogc = s.nogc();
                    elements::set_length_readonly(nogc, w.objs[o].get(nogc));
                    m.length_writable = false;
                }
            }
            Op::Next { o, from, to } => {
                let o = at(o);
                let nogc = s.nogc();
                let got = elements::next_index(nogc, w.objs[o].get(nogc), from, to);
                let want = if from < to {
                    model[o].elems.range(from..to).next().map(|(&i, _)| i)
                } else {
                    None
                };
                assert_eq!(got, want, "next index of object {o} in {from}..{to}");
            }
            Op::Prev { o, from, upto } => {
                let o = at(o);
                let nogc = s.nogc();
                let got = elements::prev_index(nogc, w.objs[o].get(nogc), from, upto);
                let want = if from <= upto {
                    model[o]
                        .elems
                        .range(from..=upto)
                        .next_back()
                        .map(|(&i, _)| i)
                } else {
                    None
                };
                assert_eq!(got, want, "previous index of object {o} in {from}..={upto}");
            }
            Op::Collect => {
                s.collect();
                check_all(s.nogc(), &w, &model);
            }
        }
    }
    s.collect();
    check_all(s.nogc(), &w, &model);
    Ok(())
}

fuzz_target!(|data: &[u8]| {
    let [flags, rest @ ..] = data else {
        return;
    };
    let mut vm = Vm::new(VmOptions {
        heap_size: 32 * u64::from(ferrojs_core::cage::CHUNK_SIZE),
        heap: HeapOptions {
            poison: flags & 8 != 0,
            verify: true,
        },
        cx: CxOptions {
            // Stress is slow; one input in eight.
            gc_stress: flags & 7 == 0,
        },
        ..VmOptions::default()
    })
    .expect("vm");
    let mut u = Unstructured::new(rest);
    vm.with(|s, t| match run(s, t, &mut u) {
        Ok(()) | Err(AllocError::OutOfMemory { .. }) => {}
        Err(e) => panic!("allocation failed: {e:?}"),
    });
});
