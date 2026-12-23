//! Ordinary objects against a plain Rust model (side task, D-125): a
//! random sequence of named-property operations (\[\[Get\]\], \[\[Set\]\],
//! \[\[DefineOwnProperty\]\] with partial data and accessor descriptors,
//! \[\[Delete\]\], \[\[PreventExtensions\]\]) and indexed-property
//! operations (element get, set, delete, array length) on a few objects
//! with prototype chains, on a real `ferrojs-vm` heap with the verifier on,
//! collections at random points and, if the first byte says so, a
//! collection before every allocation.
//!
//! The key pool is large enough to push an object past
//! `MAX_SHARED_PROPERTIES` into dictionary mode, through key-table and
//! dictionary growth, and element indices reach far enough to turn a
//! dense store sparse. Values are small integers, NaN, -0, objects and
//! heap strings (two cells per text, so SameValue has to compare
//! contents), and fresh strings made for one store and rooted only through
//! the object that holds them, so a missed edge in the tracer frees them. After every operation the result must match the model; after
//! every collection, and at the end, every object's own keys (in order),
//! attributes, values, extensibility and elements must match too.
//! Running out of heap ends the input; any other failure is a bug.
#![no_main]

use arbitrary::{Result as ArbResult, Unstructured};
use ferrojs_core::gc::{CxOptions, Root, Scope};
use ferrojs_core::heap::HeapOptions;
use ferrojs_core::{AllocError, NoGc};
use ferrojs_value::{Kind, Value};
use ferrojs_vm::object::{self, MAX_SHARED_PROPERTIES};
use ferrojs_vm::shape::Attrs;
use ferrojs_vm::{
    elements, string, Descriptor, Got, JsString, Object, PropertyValue, RootedValue, SetResult,
    Tables, Vm, VmOptions,
};
use libfuzzer_sys::fuzz_target;

/// Named keys in the pool: more than a shared shape may hold.
const KEYS: usize = MAX_SHARED_PROPERTIES as usize + 40;
/// At most this many objects.
const MAX_OBJECTS: usize = 8;
/// String texts; each has two cells.
const TEXTS: usize = 3;
/// At most this many operations per input.
const MAX_OPS: usize = 400;

#[derive(Clone, Copy, PartialEq, Debug)]
enum MVal {
    Undef,
    Int(i32),
    Nan,
    NegZero,
    Obj(usize),
    /// A heap string: its text (index into the texts).
    Str(usize),
    /// A string made just for this store and rooted by nothing but the
    /// heap: the collector has to find it through the object. Numbered
    /// in order of creation (decoded as 0, numbered when used).
    Fresh(usize),
}

/// What the implementation is handed for a value: strings also pick
/// which of the two cells with that text.
#[derive(Clone, Copy, Debug)]
struct Pick {
    v: MVal,
    cell: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum MProp {
    Data { v: MVal, w: bool, e: bool, c: bool },
    Acc { g: MVal, s: MVal, e: bool, c: bool },
}

#[derive(Clone, Copy, Default, Debug)]
struct MDesc {
    value: Option<Pick>,
    writable: Option<bool>,
    get: Option<Pick>,
    set: Option<Pick>,
    enumerable: Option<bool>,
    configurable: Option<bool>,
}

impl MDesc {
    fn is_accessor(&self) -> bool {
        self.get.is_some() || self.set.is_some()
    }
    fn is_data(&self) -> bool {
        self.value.is_some() || self.writable.is_some()
    }
}

struct MObj {
    proto: Option<usize>,
    array: bool,
    extensible: bool,
    /// Named properties in creation order.
    props: Vec<(usize, MProp)>,
    /// Elements, ascending by index.
    elems: std::collections::BTreeMap<u32, MVal>,
    length: u32,
}

impl MObj {
    fn find(&self, key: usize) -> Option<usize> {
        self.props.iter().position(|p| p.0 == key)
    }
}

/// ValidateAndApplyPropertyDescriptor (ECMA-262 §10.1.6.3), from the
/// spec text. Values compare with SameValue, which for the model's values
/// is plain equality (strings by text).
fn model_define(o: &mut MObj, key: usize, d: MDesc) -> bool {
    let v = |p: Option<Pick>| p.map(|p| p.v);
    let Some(i) = o.find(key) else {
        if !o.extensible {
            return false;
        }
        let e = d.enumerable.unwrap_or(false);
        let c = d.configurable.unwrap_or(false);
        let p = if d.is_accessor() {
            MProp::Acc {
                g: v(d.get).unwrap_or(MVal::Undef),
                s: v(d.set).unwrap_or(MVal::Undef),
                e,
                c,
            }
        } else {
            MProp::Data {
                v: v(d.value).unwrap_or(MVal::Undef),
                w: d.writable.unwrap_or(false),
                e,
                c,
            }
        };
        o.props.push((key, p));
        return true;
    };
    let current = o.props[i].1;
    if !d.is_accessor() && !d.is_data() && d.enumerable.is_none() && d.configurable.is_none() {
        return true;
    }
    let (ce, cc) = match current {
        MProp::Data { e, c, .. } | MProp::Acc { e, c, .. } => (e, c),
    };
    let cur_acc = matches!(current, MProp::Acc { .. });
    if !cc {
        if d.configurable == Some(true) || d.enumerable.is_some_and(|e| e != ce) {
            return false;
        }
        let generic = !d.is_accessor() && !d.is_data();
        if !generic && d.is_accessor() != cur_acc {
            return false;
        }
        match current {
            MProp::Acc { g, s, .. } => {
                if v(d.get).is_some_and(|x| x != g) || v(d.set).is_some_and(|x| x != s) {
                    return false;
                }
            }
            MProp::Data { v: old, w, .. } => {
                if !w && (d.writable == Some(true) || v(d.value).is_some_and(|x| x != old)) {
                    return false;
                }
            }
        }
    }
    let e = d.enumerable.unwrap_or(ce);
    let c = d.configurable.unwrap_or(cc);
    o.props[i].1 = match current {
        MProp::Data { .. } if d.is_accessor() => MProp::Acc {
            g: v(d.get).unwrap_or(MVal::Undef),
            s: v(d.set).unwrap_or(MVal::Undef),
            e,
            c,
        },
        MProp::Acc { .. } if d.is_data() => MProp::Data {
            v: v(d.value).unwrap_or(MVal::Undef),
            w: d.writable.unwrap_or(false),
            e,
            c,
        },
        MProp::Acc { g, s, .. } => MProp::Acc {
            g: v(d.get).unwrap_or(g),
            s: v(d.set).unwrap_or(s),
            e,
            c,
        },
        MProp::Data { v: old, w, .. } => MProp::Data {
            v: v(d.value).unwrap_or(old),
            w: d.writable.unwrap_or(w),
            e,
            c,
        },
    };
    true
}

#[derive(PartialEq, Debug)]
enum MGot {
    Value(MVal),
    Getter(MVal),
}

/// OrdinaryGet with the object as receiver.
fn model_get(m: &[MObj], mut o: usize, key: usize) -> MGot {
    loop {
        if let Some(i) = m[o].find(key) {
            return match m[o].props[i].1 {
                MProp::Data { v, .. } => MGot::Value(v),
                MProp::Acc { g: MVal::Undef, .. } => MGot::Value(MVal::Undef),
                MProp::Acc { g, .. } => MGot::Getter(g),
            };
        }
        match m[o].proto {
            Some(p) => o = p,
            None => return MGot::Value(MVal::Undef),
        }
    }
}

#[derive(PartialEq, Debug)]
enum MSet {
    Done(bool),
    Setter(MVal),
}

/// OrdinarySet with the object as receiver.
fn model_set(m: &mut [MObj], o: usize, key: usize, v: MVal) -> MSet {
    let mut cur = Some(o);
    while let Some(c) = cur {
        if let Some(i) = m[c].find(key) {
            match m[c].props[i].1 {
                MProp::Acc { s: MVal::Undef, .. } => return MSet::Done(false),
                MProp::Acc { s, .. } => return MSet::Setter(s),
                MProp::Data { w: false, .. } => return MSet::Done(false),
                MProp::Data { .. } if c == o => {
                    if let MProp::Data { v: old, .. } = &mut m[o].props[i].1 {
                        *old = v;
                    }
                    return MSet::Done(true);
                }
                MProp::Data { .. } => break,
            }
        }
        cur = m[c].proto;
    }
    if !m[o].extensible {
        return MSet::Done(false);
    }
    m[o].props.push((
        key,
        MProp::Data {
            v,
            w: true,
            e: true,
            c: true,
        },
    ));
    MSet::Done(true)
}

fn model_delete(o: &mut MObj, key: usize) -> bool {
    match o.find(key) {
        None => true,
        Some(i) => match o.props[i].1 {
            MProp::Data { c: false, .. } | MProp::Acc { c: false, .. } => false,
            _ => {
                o.props.remove(i);
                true
            }
        },
    }
}

/// Element \[\[Get\]\]: own, then up the chain.
fn model_elem_get(m: &[MObj], mut o: usize, index: u32) -> MVal {
    loop {
        if let Some(v) = m[o].elems.get(&index) {
            return *v;
        }
        match m[o].proto {
            Some(p) => o = p,
            None => return MVal::Undef,
        }
    }
}

/// Element \[\[Set\]\] (all elements plain data properties).
fn model_elem_set(o: &mut MObj, index: u32, v: MVal) -> bool {
    if index > elements::MAX_INDEX {
        return false;
    }
    if !o.elems.contains_key(&index) && !o.extensible {
        return false;
    }
    o.elems.insert(index, v);
    if o.array && index >= o.length {
        o.length = index + 1;
    }
    true
}

/// The engine side: rooted objects, string cells and keys.
struct World<'s> {
    objs: Vec<Root<'s, Object>>,
    strs: Vec<[Root<'s, JsString>; 2]>,
    /// Key atoms, interned on first use.
    keys: Vec<Option<Root<'s, JsString>>>,
}

impl<'s> World<'s> {
    /// The atom for key `k`, interning it on first use.
    fn key(
        &mut self,
        s: &mut Scope<'s>,
        t: &mut Tables,
        k: usize,
    ) -> Result<Root<'s, JsString>, AllocError> {
        if let Some(r) = self.keys[k] {
            return Ok(r);
        }
        let a = string::atom(s, t, &key_text(k))?.bind(s.nogc());
        let r = s.root(a);
        self.keys[k] = Some(r);
        Ok(r)
    }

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
            MVal::Fresh(n) => {
                let g = string::alloc_str(s, &fresh_text(n))?.bind(s.nogc());
                RootedValue::String(s.root(g))
            }
        })
    }

    fn rooted_opt<'i>(
        &self,
        s: &mut Scope<'i>,
        p: Option<Pick>,
    ) -> Result<Option<RootedValue<'i>>, AllocError> {
        p.map(|p| self.rooted(s, p)).transpose()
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

fn key_text(k: usize) -> String {
    format!("k{k}")
}

fn attrs_of(p: MProp) -> Attrs {
    let bit = |on: bool, a: Attrs| if on { a.0 } else { 0 };
    Attrs(match p {
        MProp::Data { w, e, c, .. } => {
            bit(w, Attrs::WRITABLE) | bit(e, Attrs::ENUMERABLE) | bit(c, Attrs::CONFIGURABLE)
        }
        MProp::Acc { e, c, .. } => {
            Attrs::ACCESSOR.0 | bit(e, Attrs::ENUMERABLE) | bit(c, Attrs::CONFIGURABLE)
        }
    })
}

/// One decoded operation.
#[derive(Debug)]
enum Op {
    NewObject { proto: Option<u8>, inline: u16 },
    NewArray { proto: Option<u8> },
    Get { o: u8, k: usize },
    Set { o: u8, k: usize, v: Pick },
    Define { o: u8, k: usize, d: MDesc },
    DefineMany { o: u8, from: usize, count: usize },
    Delete { o: u8, k: usize },
    PreventExtensions { o: u8 },
    ElemGet { o: u8, i: u32 },
    ElemSet { o: u8, i: u32, v: Pick },
    ElemDelete { o: u8, i: u32 },
    SetLength { o: u8, len: u32 },
    Collect,
}

fn pick(u: &mut Unstructured<'_>) -> ArbResult<Pick> {
    let v = match u.int_in_range(0..=8u8)? {
        0 => MVal::Undef,
        1 => MVal::Nan,
        2 => MVal::NegZero,
        3 | 4 => MVal::Obj(usize::from(u.int_in_range(0..=MAX_OBJECTS as u8 - 1)?)),
        5 => MVal::Str(usize::from(u.int_in_range(0..=TEXTS as u8 - 1)?)),
        6 => MVal::Fresh(0),
        _ => MVal::Int(i32::from(u.int_in_range(-1..=2i8)?)),
    };
    Ok(Pick {
        v,
        cell: usize::from(u.arbitrary::<bool>()?),
    })
}

/// A key: usually one of the first few, so operations meet each other.
fn key(u: &mut Unstructured<'_>) -> ArbResult<usize> {
    Ok(if u.arbitrary::<bool>()? {
        usize::from(u.int_in_range(0..=5u8)?)
    } else {
        u.int_in_range(0..=KEYS - 1)?
    })
}

/// An element index: small, near a dense store's edge, or far.
fn index(u: &mut Unstructured<'_>) -> ArbResult<u32> {
    Ok(match u.int_in_range(0..=5u8)? {
        0..=2 => u32::from(u.int_in_range(0..=15u8)?),
        3 => u32::from(u.int_in_range(16..=80u8)?),
        4 => [100, 1000, 1 << 20, (1 << 20) + 1][usize::from(u.int_in_range(0..=3u8)?)],
        _ => [elements::MAX_INDEX - 1, elements::MAX_INDEX, u32::MAX]
            [usize::from(u.int_in_range(0..=2u8)?)],
    })
}

fn opt_bool(u: &mut Unstructured<'_>) -> ArbResult<Option<bool>> {
    Ok(match u.int_in_range(0..=2u8)? {
        0 => None,
        1 => Some(false),
        _ => Some(true),
    })
}

fn opt_pick(u: &mut Unstructured<'_>) -> ArbResult<Option<Pick>> {
    Ok(if u.arbitrary::<bool>()? {
        Some(pick(u)?)
    } else {
        None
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
    Ok(match u.int_in_range(0..=20u8)? {
        0 => Op::NewObject {
            proto: proto(u)?,
            inline: [0, 1, 4, 300][usize::from(u.int_in_range(0..=3u8)?)],
        },
        1 => Op::NewArray { proto: proto(u)? },
        2 | 3 => Op::Get {
            o: o(u)?,
            k: key(u)?,
        },
        4 | 5 => Op::Set {
            o: o(u)?,
            k: key(u)?,
            v: pick(u)?,
        },
        6..=8 => {
            let (o, k) = (o(u)?, key(u)?);
            // Data, accessor or generic: never both.
            let mut d = MDesc {
                enumerable: opt_bool(u)?,
                configurable: opt_bool(u)?,
                ..MDesc::default()
            };
            match u.int_in_range(0..=2u8)? {
                0 => {
                    d.value = opt_pick(u)?;
                    d.writable = opt_bool(u)?;
                }
                1 => {
                    d.get = opt_pick(u)?;
                    d.set = opt_pick(u)?;
                }
                _ => {}
            }
            Op::Define { o, k, d }
        }
        9 => Op::DefineMany {
            o: o(u)?,
            from: u.int_in_range(0..=KEYS - 1)?,
            count: u.int_in_range(1..=KEYS)?,
        },
        10 | 11 => Op::Delete {
            o: o(u)?,
            k: key(u)?,
        },
        12 => Op::PreventExtensions { o: o(u)? },
        13 => Op::ElemGet {
            o: o(u)?,
            i: index(u)?,
        },
        14 | 15 => Op::ElemSet {
            o: o(u)?,
            i: index(u)?,
            v: pick(u)?,
        },
        16 => Op::ElemDelete {
            o: o(u)?,
            i: index(u)?,
        },
        17 => Op::SetLength {
            o: o(u)?,
            len: index(u)?.min(elements::MAX_INDEX + 1),
        },
        _ => Op::Collect,
    })
}

/// Checks every object against the model.
fn check_all(nogc: NoGc<'_>, w: &World<'_>, model: &[MObj]) {
    for (n, (o, m)) in w.objs.iter().zip(model).enumerate() {
        let obj = o.get(nogc);
        let keys: Vec<String> = object::own_keys(nogc, obj)
            .into_iter()
            .map(|k| string::to_rust(nogc, k))
            .collect();
        let want: Vec<String> = m.props.iter().map(|p| key_text(p.0)).collect();
        assert_eq!(keys, want, "own keys of object {n}");
        for &(k, p) in &m.props {
            let (got, attrs) = object::get_own(
                nogc,
                obj,
                w.keys[k].expect("used keys are interned").get(nogc),
            )
            .expect("a key in the model");
            assert_eq!(attrs, attrs_of(p), "attributes of object {n} key {k}");
            match (got, p) {
                (PropertyValue::Data(v), MProp::Data { v: want, .. }) => {
                    assert_eq!(w.model_of(nogc, v), want, "object {n} key {k}");
                }
                (PropertyValue::Accessor { get, set }, MProp::Acc { g, s, .. }) => {
                    assert_eq!(w.model_of(nogc, get), g, "getter of object {n} key {k}");
                    assert_eq!(w.model_of(nogc, set), s, "setter of object {n} key {k}");
                }
                (got, want) => panic!("object {n} key {k}: {got:?}, model {want:?}"),
            }
        }
        assert_eq!(
            object::is_extensible(nogc, obj),
            m.extensible,
            "extensibility of object {n}"
        );
        assert_eq!(
            object::prototype(nogc, obj).map(|p| p.offset()),
            m.proto.map(|p| w.objs[p].get(nogc).offset()),
            "prototype of object {n}"
        );
        assert_eq!(elements::is_array(nogc, obj), m.array);
        assert_eq!(
            elements::length(nogc, obj),
            m.length,
            "length of object {n}"
        );
        let idx: Vec<u32> = m.elems.keys().copied().collect();
        assert_eq!(elements::keys(nogc, obj), idx, "element keys of object {n}");
        for (&i, &v) in &m.elems {
            let got = elements::get_own(nogc, obj, i).expect("an element in the model");
            assert_eq!(w.model_of(nogc, got), v, "object {n} element {i}");
        }
    }
}

fn run(s: &mut Scope<'_>, t: &mut Tables, u: &mut Unstructured<'_>) -> Result<(), AllocError> {
    let mut w = World {
        objs: Vec::new(),
        strs: Vec::new(),
        keys: vec![None; KEYS],
    };
    for t in 0..TEXTS {
        let mut cell = || -> Result<Root<'_, JsString>, AllocError> {
            let c = string::alloc_str(s, &text_of(t))?.bind(s.nogc());
            Ok(s.root(c))
        };
        let pair = [cell()?, cell()?];
        w.strs.push(pair);
    }
    // Object 0 always exists, so values can name it.
    let first = object::new_object(s, t, None, object::DEFAULT_INLINE)?.bind(s.nogc());
    w.objs.push(s.root(first));
    let mut model = vec![MObj {
        proto: None,
        array: false,
        extensible: true,
        props: Vec::new(),
        elems: Default::default(),
        length: 0,
    }];

    let fresh = std::cell::Cell::new(0usize);
    for _ in 0..MAX_OPS {
        let Ok(op) = op(u) else { break };
        let n = w.objs.len();
        // Object indices wrap onto the objects there are; values naming an
        // object that doesn't exist yet name object 0.
        // Fresh strings get their numbers here.
        let fix = |p: Pick| match p.v {
            MVal::Obj(i) if i >= n => Pick {
                v: MVal::Obj(0),
                ..p
            },
            MVal::Fresh(_) => {
                fresh.set(fresh.get() + 1);
                Pick {
                    v: MVal::Fresh(fresh.get()),
                    ..p
                }
            }
            _ => p,
        };
        let at = |o: u8| usize::from(o) % n;
        match op {
            Op::NewObject { proto, inline } if n < MAX_OBJECTS => {
                let proto = proto.map(at);
                let o = object::new_object(s, t, proto.map(|p| w.objs[p]), u32::from(inline))?
                    .bind(s.nogc());
                w.objs.push(s.root(o));
                model.push(MObj {
                    proto,
                    array: false,
                    extensible: true,
                    props: Vec::new(),
                    elems: Default::default(),
                    length: 0,
                });
            }
            Op::NewArray { proto } if n < MAX_OBJECTS => {
                let proto = proto.map(at);
                let o = elements::new_array(s, t, proto.map(|p| w.objs[p]))?.bind(s.nogc());
                w.objs.push(s.root(o));
                model.push(MObj {
                    proto,
                    array: true,
                    extensible: true,
                    props: Vec::new(),
                    elems: Default::default(),
                    length: 0,
                });
            }
            Op::NewObject { .. } | Op::NewArray { .. } => {}
            Op::Get { o, k } => {
                let o = at(o);
                let key = w.key(s, t, k)?;
                let nogc = s.nogc();
                let got = match object::get(nogc, w.objs[o].get(nogc), key.get(nogc)) {
                    Got::Value(v) => MGot::Value(w.model_of(nogc, v)),
                    Got::Getter(g) => MGot::Getter(w.model_of(nogc, g)),
                };
                assert_eq!(got, model_get(&model, o, k), "get object {o} key {k}");
            }
            Op::Set { o, k, v } => {
                let (o, v) = (at(o), fix(v));
                let key = w.key(s, t, k)?;
                let got = s.scope(|i| {
                    let v = w.rooted(i, v)?;
                    object::set(i, w.objs[o], key, v)
                })?;
                let nogc = s.nogc();
                let got = match got {
                    SetResult::Done(b) => MSet::Done(b),
                    SetResult::Setter(f) => MSet::Setter(w.model_of(nogc, f)),
                };
                assert_eq!(
                    got,
                    model_set(&mut model, o, k, v.v),
                    "set object {o} key {k}"
                );
            }
            Op::Define { o, k, d } => {
                let o = at(o);
                let d = MDesc {
                    value: d.value.map(fix),
                    get: d.get.map(fix),
                    set: d.set.map(fix),
                    ..d
                };
                let key = w.key(s, t, k)?;
                let got = s.scope(|i| {
                    let desc = Descriptor {
                        value: w.rooted_opt(i, d.value)?,
                        writable: d.writable,
                        get: w.rooted_opt(i, d.get)?,
                        set: w.rooted_opt(i, d.set)?,
                        enumerable: d.enumerable,
                        configurable: d.configurable,
                    };
                    object::define_property(i, w.objs[o], key, desc)
                })?;
                let want = model_define(&mut model[o], k, d);
                assert_eq!(got, want, "define object {o} key {k} with {d:?}");
            }
            Op::DefineMany { o, from, count } => {
                let o = at(o);
                for j in 0..count {
                    let k = (from + j) % KEYS;
                    let v = Pick {
                        v: MVal::Int((j % 3) as i32),
                        cell: 0,
                    };
                    let key = w.key(s, t, k)?;
                    let v_ = w.rooted(s, v)?;
                    let got = object::set(s, w.objs[o], key, v_)?;
                    let got = match got {
                        SetResult::Done(b) => MSet::Done(b),
                        SetResult::Setter(f) => MSet::Setter(w.model_of(s.nogc(), f)),
                    };
                    assert_eq!(
                        got,
                        model_set(&mut model, o, k, v.v),
                        "set object {o} key {k}"
                    );
                }
            }
            Op::Delete { o, k } => {
                let o = at(o);
                let key = w.key(s, t, k)?;
                let got = object::delete(s, w.objs[o], key)?;
                assert_eq!(
                    got,
                    model_delete(&mut model[o], k),
                    "delete object {o} key {k}"
                );
            }
            Op::PreventExtensions { o } => {
                let o = at(o);
                object::prevent_extensions(s, w.objs[o])?;
                model[o].extensible = false;
            }
            Op::ElemGet { o, i } => {
                let o = at(o);
                let nogc = s.nogc();
                let got = w.model_of(nogc, elements::get(nogc, w.objs[o].get(nogc), i));
                assert_eq!(got, model_elem_get(&model, o, i), "object {o} element {i}");
            }
            Op::ElemSet { o, i, v } => {
                let (o, v) = (at(o), fix(v));
                let got = s.scope(|sc| {
                    let v = w.rooted(sc, v)?;
                    elements::set(sc, w.objs[o], i, v)
                })?;
                assert_eq!(
                    got,
                    model_elem_set(&mut model[o], i, v.v),
                    "set object {o} element {i}"
                );
            }
            Op::ElemDelete { o, i } => {
                let o = at(o);
                let nogc = s.nogc();
                assert!(elements::delete(nogc, w.objs[o].get(nogc), i));
                model[o].elems.remove(&i);
            }
            Op::SetLength { o, len } => {
                let o = at(o);
                // An array length is at most 2^32 - 1; the store keeps it
                // in a u32.
                let got = elements::set_length(s, w.objs[o], len)?;
                let m = &mut model[o];
                assert_eq!(got, m.array, "set_length on object {o}");
                if m.array {
                    m.elems.retain(|&i, _| i < len);
                    m.length = len;
                }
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
        heap_size: 64 * u64::from(ferrojs_core::cage::CHUNK_SIZE),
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
