//! String cells and the atom table (ARCHITECTURE.md §5.4, D-038).
//!
//! Layout: header (kind, flags in bits 8..16, length in UTF-16 code units
//! in bits 32..64), then the units: one byte each if every unit is below
//! 256 (Latin-1), else two bytes each, little-endian. Strings are
//! immutable. Atoms are strings interned in [`Tables`], so two atoms with
//! the same contents are the same cell and property keys compare by
//! reference.
//!
//! A **rope** (task 1.17, D-067) is a string cell with the [`ROPE`] flag:
//! instead of units it holds two string references, `left` and `right`,
//! and its contents are theirs, one after the other. [`concat`] makes one
//! for any result of at least [`MIN_ROPE`] units, so `s += 'x'` in a loop
//! costs a 16-byte cell per step instead of a copy of `s`. Both halves are
//! never empty, so each is strictly shorter than the rope. Readers
//! ([`units`], [`units_at`]) walk the tree without recursion; ropes are
//! never atoms (atoms are made from units, so they are flat). [`flatten`]
//! copies a rope's contents into a flat string once and turns the rope
//! into an indirection to it (the [`FLAT`] flag, both halves pointing at
//! the copy), so a rope that is read again and again is walked only once
//! and its old halves can be collected. The interpreter flattens a rope
//! before indexing it, converting it to a number and comparing it
//! (relational comparison, and `==` between strings of one length), but
//! not in `===` (which must not allocate) or when using it as a property
//! key (a check there cost 7% on the property benchmarks; such a key is
//! walked on each use).

use ferrojs_core::gc::{Root, Scope};
use ferrojs_core::{AllocError, Gc, NoGc, Unbound};

use crate::{CellKind, Tables};

/// Type marker for string cells.
pub struct JsString;

/// Flag: units are stored as two bytes.
const TWO_BYTE: u64 = 1 << 8;
/// Flag: the string is an interned atom.
const ATOM: u64 = 1 << 9;
/// Flag, with [`ATOM`]: [`is_plain_key`] has classified the atom, and
/// [`PLAIN_KEY`] holds its answer.
const KEY_CHECKED: u64 = 1 << 12;
/// Flag, with [`KEY_CHECKED`]: the atom works as a named property key
/// just as it stands.
const PLAIN_KEY: u64 = 1 << 13;
/// Flag: the cell is a rope; `left` and `right` replace the units.
pub const ROPE: u64 = 1 << 10;
/// Flag, with [`ROPE`]: the rope has been flattened; both halves now
/// point at one flat string with its contents.
pub const FLAT: u64 = 1 << 11;
const DATA: u32 = 8;
/// A rope's left half (a string reference).
pub const ROPE_LEFT: u32 = 8;
/// A rope's right half (a string reference).
pub const ROPE_RIGHT: u32 = 12;
/// The size of a rope cell.
pub const ROPE_SIZE: u32 = 16;
/// Concatenations shorter than this many units are copied into a flat
/// string: a rope cell is as big as a short string, and reading a flat
/// string is cheaper.
pub const MIN_ROPE: u32 = 13;

/// Allocates a string with the given UTF-16 code units.
pub fn alloc_units(s: &mut Scope<'_>, units: &[u16]) -> Result<Unbound<JsString>, AllocError> {
    alloc_with_flags(s, units, 0)
}

/// Allocates a string from Rust text (converted to UTF-16).
pub fn alloc_str(s: &mut Scope<'_>, text: &str) -> Result<Unbound<JsString>, AllocError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    alloc_units(s, &units)
}

fn alloc_with_flags(
    s: &mut Scope<'_>,
    units: &[u16],
    flags: u64,
) -> Result<Unbound<JsString>, AllocError> {
    let len = u32::try_from(units.len()).map_err(|_| AllocError::BadSize(units.len() as u64))?;
    let two_byte = units.iter().any(|&u| u > 0xff);
    let too_big = || AllocError::BadSize(units.len() as u64 * 2);
    let bytes = if two_byte {
        len.checked_mul(2).ok_or_else(too_big)?
    } else {
        len
    };
    let size = DATA.checked_add(bytes).ok_or_else(too_big)?;
    let cell = s.alloc::<JsString>(size)?;
    let nogc = s.nogc();
    let g = cell.bind(nogc);
    let mut header = CellKind::String as u64 | flags | (len as u64) << 32;
    if two_byte {
        header |= TWO_BYTE;
        let data: Vec<u8> = units.iter().flat_map(|u| u.to_le_bytes()).collect();
        nogc.write_bytes(g, DATA, &data);
    } else {
        let data: Vec<u8> = units.iter().map(|&u| u as u8).collect();
        nogc.write_bytes(g, DATA, &data);
    }
    nogc.write_u64(g, 0, header);
    Ok(g.unbind())
}

/// The length in UTF-16 code units.
pub fn len(nogc: NoGc<'_>, s: Gc<'_, JsString>) -> u32 {
    (header(nogc, s) >> 32) as u32
}

fn header(nogc: NoGc<'_>, s: Gc<'_, JsString>) -> u64 {
    let h = nogc.read_u64(s, 0);
    debug_assert_eq!(h as u8, CellKind::String as u8, "not a string cell");
    h
}

/// The string's UTF-16 code units.
pub fn units(nogc: NoGc<'_>, s: Gc<'_, JsString>) -> Vec<u16> {
    let _ = header(nogc, s);
    units_at(nogc.cage(), s.offset())
}

/// The code units of the string cell at `offset`, read straight from the
/// cage: for string references held as value bits. The caller vouches
/// that `offset` is a live string cell (a wrong one panics or reads
/// garbage; it can't break memory safety).
///
/// A flat string (or a flattened rope) is copied in one go. A rope is
/// read from its end: the right half first, then the left, with an
/// explicit stack, so a rope built by appending (deep on the left) needs a
/// stack of two entries, and no rope can overflow the Rust stack.
/// Every rope's halves are checked to be non-empty and to add up to its
/// length, so even a corrupt heap can't make the walk loop forever.
pub fn units_at(cage: &ferrojs_core::Cage, offset: u32) -> Vec<u16> {
    let (h, len) = string_header(cage, offset);
    if h & ROPE == 0 {
        return flat_units(cage, offset, h, len as usize);
    }
    if h & FLAT != 0 {
        let target = flat_target(cage, offset, len);
        return flat_units(cage, target, cage.read_u64(target), len as usize);
    }
    let mut out = vec![0u16; len as usize];
    let mut end = out.len();
    let mut bytes = Vec::new();
    let mut stack = vec![offset];
    while let Some(cell) = stack.pop() {
        let (mut h, n) = string_header(cage, cell);
        let mut cell = cell;
        if h & FLAT != 0 {
            cell = flat_target(cage, cell, n);
            h = cage.read_u64(cell);
        }
        if h & ROPE != 0 {
            let left = cage.read_u32(cell + ROPE_LEFT);
            let right = cage.read_u32(cell + ROPE_RIGHT);
            let (ln, rn) = (string_header(cage, left).1, string_header(cage, right).1);
            assert!(
                ln > 0 && rn > 0 && ln.checked_add(rn) == Some(n),
                "rope {cell:#x} has halves of {ln} and {rn} units, not {n}"
            );
            stack.push(left);
            stack.push(right);
            continue;
        }
        let n = n as usize;
        let start = end
            .checked_sub(n)
            .expect("rope halves longer than the rope");
        let dst = &mut out[start..end];
        if h & TWO_BYTE != 0 {
            bytes.resize(2 * n, 0);
            cage.read_bytes(cell + DATA, &mut bytes);
            for (d, c) in dst.iter_mut().zip(bytes.chunks_exact(2)) {
                *d = u16::from_le_bytes([c[0], c[1]]);
            }
        } else {
            bytes.resize(n, 0);
            cage.read_bytes(cell + DATA, &mut bytes);
            for (d, &b) in dst.iter_mut().zip(&bytes) {
                *d = u16::from(b);
            }
        }
        end = start;
    }
    assert_eq!(end, 0, "rope shorter than its length");
    out
}

/// The units of the flat string cell at `offset` with header `h`.
fn flat_units(cage: &ferrojs_core::Cage, offset: u32, h: u64, len: usize) -> Vec<u16> {
    if h & TWO_BYTE != 0 {
        let mut bytes = vec![0u8; 2 * len];
        cage.read_bytes(offset + DATA, &mut bytes);
        bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect()
    } else {
        let mut bytes = vec![0u8; len];
        cage.read_bytes(offset + DATA, &mut bytes);
        bytes.into_iter().map(u16::from).collect()
    }
}

/// The flat string a flattened rope at `offset` (of `len` units) points
/// at, checked to be flat and as long as the rope.
fn flat_target(cage: &ferrojs_core::Cage, offset: u32, len: u32) -> u32 {
    let target = cage.read_u32(offset + ROPE_LEFT);
    let (h, n) = string_header(cage, target);
    assert!(
        h & ROPE == 0 && n == len,
        "flattened rope {offset:#x} points at a bad string"
    );
    target
}

/// Code unit `i` of `s`, if `i` is below its length: read in place from a
/// flat string or a flattened rope, else from a copy of the units.
pub fn unit_at(nogc: NoGc<'_>, s: Gc<'_, JsString>, i: u32) -> Option<u16> {
    let (mut h, len) = string_header(nogc.cage(), s.offset());
    if i >= len {
        return None;
    }
    let mut cell = s.offset();
    if h & FLAT != 0 {
        cell = flat_target(nogc.cage(), cell, len);
        h = nogc.cage().read_u64(cell);
    }
    if h & ROPE != 0 {
        return Some(units_at(nogc.cage(), cell)[i as usize]);
    }
    let cage = nogc.cage();
    Some(if h & TWO_BYTE != 0 {
        let mut b = [0u8; 2];
        cage.read_bytes(cell + DATA + 2 * i, &mut b);
        u16::from_le_bytes(b)
    } else {
        let mut b = [0u8; 1];
        cage.read_bytes(cell + DATA + i, &mut b);
        u16::from(b[0])
    })
}

/// The flat cell holding the units of the string cell at `offset` (itself,
/// or the copy a flattened rope points at), with its header and length;
/// `None` for a rope that hasn't been flattened.
fn flat_cell(cage: &ferrojs_core::Cage, offset: u32) -> Option<(u32, u64, u32)> {
    let (h, len) = string_header(cage, offset);
    if h & ROPE == 0 {
        return Some((offset, h, len));
    }
    if h & FLAT != 0 {
        let target = flat_target(cage, offset, len);
        return Some((target, cage.read_u64(target), len));
    }
    None
}

/// How many code units [`equal_at`] and [`compare_at`] read per step, into
/// buffers on the stack.
const CHUNK: u32 = 64;

/// Code units `start .. start + out.len()` of the flat string cell `cell`
/// with header `h`, decoded into `out`.
fn read_units(cage: &ferrojs_core::Cage, cell: u32, h: u64, start: u32, out: &mut [u16]) {
    let mut bytes = [0u8; 2 * CHUNK as usize];
    let n = out.len();
    if h & TWO_BYTE != 0 {
        let b = &mut bytes[..2 * n];
        cage.read_bytes(cell + DATA + 2 * start, b);
        for (d, c) in out.iter_mut().zip(b.chunks_exact(2)) {
            *d = u16::from_le_bytes([c[0], c[1]]);
        }
    } else {
        let b = &mut bytes[..n];
        cage.read_bytes(cell + DATA + start, b);
        for (d, &c) in out.iter_mut().zip(b.iter()) {
            *d = u16::from(c);
        }
    }
}

/// Code-unit order of the flat string cells `a` and `b` (headers `ha` and
/// `hb`, lengths `la` and `lb`), read in place in chunks.
fn compare_flat(
    cage: &ferrojs_core::Cage,
    (a, ha, la): (u32, u64, u32),
    (b, hb, lb): (u32, u64, u32),
) -> std::cmp::Ordering {
    let common = la.min(lb);
    let mut i = 0;
    if (ha | hb) & TWO_BYTE == 0 {
        // Both Latin-1: byte order is code-unit order.
        let (mut x, mut y) = ([0u8; CHUNK as usize], [0u8; CHUNK as usize]);
        while i < common {
            let n = (common - i).min(CHUNK) as usize;
            cage.read_bytes(a + DATA + i, &mut x[..n]);
            cage.read_bytes(b + DATA + i, &mut y[..n]);
            let o = x[..n].cmp(&y[..n]);
            if o.is_ne() {
                return o;
            }
            i += n as u32;
        }
    } else {
        let (mut x, mut y) = ([0u16; CHUNK as usize], [0u16; CHUNK as usize]);
        while i < common {
            let n = (common - i).min(CHUNK) as usize;
            read_units(cage, a, ha, i, &mut x[..n]);
            read_units(cage, b, hb, i, &mut y[..n]);
            let o = x[..n].cmp(&y[..n]);
            if o.is_ne() {
                return o;
            }
            i += n as u32;
        }
    }
    la.cmp(&lb)
}

/// Whether the string cells at offsets `a` and `b` have the same code
/// units, read straight from the cage like [`units_at`] (the caller
/// vouches that both are live string cells). Different lengths answer
/// without reading the units; flat strings and flattened ropes are
/// compared in place, with no allocation; a rope that hasn't been
/// flattened is copied out first.
pub fn equal_at(cage: &ferrojs_core::Cage, a: u32, b: u32) -> bool {
    if a == b {
        return true;
    }
    if string_header(cage, a).1 != string_header(cage, b).1 {
        return false;
    }
    match (flat_cell(cage, a), flat_cell(cage, b)) {
        (Some(x), Some(y)) => compare_flat(cage, x, y).is_eq(),
        _ => units_at(cage, a) == units_at(cage, b),
    }
}

/// Code-unit order of the string cells at offsets `a` and `b` (the
/// comparison of IsLessThan step 3 for two strings, ECMA-262 §7.2.13):
/// a proper prefix is less. Read in place like [`equal_at`].
pub fn compare_at(cage: &ferrojs_core::Cage, a: u32, b: u32) -> std::cmp::Ordering {
    if a == b {
        return std::cmp::Ordering::Equal;
    }
    match (flat_cell(cage, a), flat_cell(cage, b)) {
        (Some(x), Some(y)) => compare_flat(cage, x, y),
        _ => units_at(cage, a).cmp(&units_at(cage, b)),
    }
}

/// Whether `a` and `b` have the same code units ([`equal_at`]).
pub fn equal(nogc: NoGc<'_>, a: Gc<'_, JsString>, b: Gc<'_, JsString>) -> bool {
    equal_at(nogc.cage(), a.offset(), b.offset())
}

/// Code-unit order of `a` and `b` ([`compare_at`]).
pub fn compare(nogc: NoGc<'_>, a: Gc<'_, JsString>, b: Gc<'_, JsString>) -> std::cmp::Ordering {
    compare_at(nogc.cage(), a.offset(), b.offset())
}

/// Flattens rope `r` (does nothing to a flat string or a rope already
/// flattened): allocates a flat string with its contents and points both
/// halves at it, so later reads take one hop and the old halves are
/// garbage unless something else holds them.
pub fn flatten(s: &mut Scope<'_>, r: Root<'_, JsString>) -> Result<(), AllocError> {
    let nogc = s.nogc();
    let g = r.get(nogc);
    let h = header(nogc, g);
    if h & ROPE == 0 || h & FLAT != 0 {
        return Ok(());
    }
    let u = units(nogc, g);
    let flat = alloc_units(s, &u)?;
    let nogc = s.nogc();
    let flat = flat.bind(nogc);
    let g = r.get(nogc);
    nogc.write_ref(g, ROPE_LEFT, Some(flat));
    nogc.write_ref(g, ROPE_RIGHT, Some(flat));
    nogc.write_u64(g, 0, h | FLAT);
    Ok(())
}

/// The header and length of the string cell at `offset`.
fn string_header(cage: &ferrojs_core::Cage, offset: u32) -> (u64, u32) {
    let h = cage.read_u64(offset);
    assert_eq!(h as u8, CellKind::String as u8, "not a string cell");
    (h, (h >> 32) as u32)
}

/// Whether `s` is a rope that hasn't been flattened.
pub fn needs_flatten(nogc: NoGc<'_>, s: Gc<'_, JsString>) -> bool {
    header(nogc, s) & (ROPE | FLAT) == ROPE
}

/// Whether `s` is a rope.
pub fn is_rope(nogc: NoGc<'_>, s: Gc<'_, JsString>) -> bool {
    header(nogc, s) & ROPE != 0
}

/// The concatenation of `a` and `b` (the string-concatenation step of
/// ApplyStringOrNumericBinaryOperator): `a` or `b` itself if the other is
/// empty, a flat copy if the result is shorter than [`MIN_ROPE`], else a
/// rope over both. The caller bounds the length (`MAX_STRING_UNITS`).
pub fn concat(
    s: &mut Scope<'_>,
    a: Root<'_, JsString>,
    b: Root<'_, JsString>,
) -> Result<Unbound<JsString>, AllocError> {
    let nogc = s.nogc();
    let (ga, gb) = (a.get(nogc), b.get(nogc));
    let (la, lb) = (len(nogc, ga), len(nogc, gb));
    if lb == 0 {
        return Ok(ga.unbind());
    }
    if la == 0 {
        return Ok(gb.unbind());
    }
    let total = la
        .checked_add(lb)
        .ok_or(AllocError::BadSize(u64::from(la) + u64::from(lb)))?;
    if total < MIN_ROPE {
        let mut u = units(nogc, ga);
        u.extend_from_slice(&units(nogc, gb));
        return alloc_units(s, &u);
    }
    let cell = s.alloc::<JsString>(ROPE_SIZE)?;
    let nogc = s.nogc();
    let g = cell.bind(nogc);
    nogc.write_ref(g, ROPE_LEFT, Some(a.get(nogc)));
    nogc.write_ref(g, ROPE_RIGHT, Some(b.get(nogc)));
    nogc.write_u64(
        g,
        0,
        CellKind::String as u64 | ROPE | u64::from(total) << 32,
    );
    Ok(g.unbind())
}

/// The string as Rust text (lone surrogates become U+FFFD).
pub fn to_rust(nogc: NoGc<'_>, s: Gc<'_, JsString>) -> String {
    String::from_utf16_lossy(&units(nogc, s))
}

/// Whether `s` is an interned atom.
pub fn is_atom(nogc: NoGc<'_>, s: Gc<'_, JsString>) -> bool {
    header(nogc, s) & ATOM != 0
}

/// Whether `s` is an atom that works as a named property key just as it
/// stands: not an array index, not `length`, and named by no unfinished
/// built-in list (`__proto__` is on one). The interpreter's `o.name` fast
/// path uses it instead of copying the units and looking the atom up
/// again by hash.
///
/// Decided on the first call for each atom and kept in its header (two
/// flag bits nothing else reads), so atoms never used as `o.name` (keys
/// made at run time, `o['k' + i]`) cost nothing extra.
pub fn is_plain_key(nogc: NoGc<'_>, s: Gc<'_, JsString>) -> bool {
    let h = header(nogc, s);
    if h & ATOM == 0 {
        return false;
    }
    if h & KEY_CHECKED != 0 {
        return h & PLAIN_KEY != 0;
    }
    let u = units(nogc, s);
    let plain = ferrojs_bytecode::number::array_index_of_units(&u).is_none()
        && !u.iter().copied().eq("length".encode_utf16())
        && !crate::builtins::names_unfinished(&u);
    let flags = if plain {
        KEY_CHECKED | PLAIN_KEY
    } else {
        KEY_CHECKED
    };
    nogc.write_u64(s, 0, h | flags);
    plain
}

/// The atom with these code units, interning it if needed.
pub fn atom_units(
    s: &mut Scope<'_>,
    t: &mut Tables,
    units: &[u16],
) -> Result<Unbound<JsString>, AllocError> {
    if let Some(g) = t.atoms.get(units) {
        return Ok(g.get(s.nogc()).unbind());
    }
    let a = alloc_with_flags(s, units, ATOM)?;
    let nogc = s.nogc();
    let g = a.bind(nogc);
    t.atoms.insert(units.to_vec(), nogc.global(g));
    Ok(g.unbind())
}

/// The atom for Rust text, interning it if needed.
pub fn atom(
    s: &mut Scope<'_>,
    t: &mut Tables,
    text: &str,
) -> Result<Unbound<JsString>, AllocError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    atom_units(s, t, &units)
}
