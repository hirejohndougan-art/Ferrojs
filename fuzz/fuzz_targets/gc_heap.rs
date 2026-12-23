//! The cell allocator and mark-sweep collector of `ferrojs-core` (D-022,
//! D-023, D-027) against a model.
//!
//! A random sequence of allocations (small cells in every size class and
//! large cells spanning several chunks), reference stores between cells,
//! root changes, payload rewrites, collections and verifier runs drives a
//! real [`Heap`] over a small cage. Every cell is also kept in a plain
//! Rust model (its offset, slot size, references and payload seed), and:
//!
//! - every allocation is 8-byte aligned, above the null region, reads as
//!   zero, does not overlap any cell still in the model, and gets the slot
//!   size its size class (or rounding, for large cells) predicts;
//! - `allocated_bytes` always equals the slot sizes of the cells in the
//!   model;
//! - after a collection, exactly the cells the model can reach from the
//!   roots are live, with their references and payload bytes unchanged,
//!   every other cell is no longer live, and the collection's live and
//!   freed byte counts match the model.
//!
//! The heap verifier is always on (so every write is also checked to land
//! inside one live cell); the input picks whether freed cells are
//! poisoned. Running out of cage space is allowed (the allocation is
//! skipped); nothing else may fail.
#![no_main]

use arbitrary::Arbitrary;
use ferrojs_core::cage::{Cage, CHUNK_SIZE, NULL_REGION};
use ferrojs_core::heap::{
    AllocError, Heap, HeapOptions, Trace, CELL_ALIGN, FREED_KIND, LARGE_CELL, SIZE_CLASSES,
};
use libfuzzer_sys::fuzz_target;

/// Usable chunks in the cage (chunk 0 is never handed out).
const CAGE_CHUNKS: u64 = 24;
/// Most references a cell holds.
const MAX_REFS: u32 = 8;
/// Most cells in the model at once; allocations past it are skipped.
const MAX_CELLS: usize = 192;
/// Most operations run per input.
const MAX_OPS: usize = 512;
/// The kind byte of every fuzz cell. Never `FREED_KIND`.
const KIND: u8 = 0x5a;
/// Large cells are read back at this stride (plus their first and last
/// bytes) rather than in full, to keep inputs fast.
const LARGE_STRIDE: u32 = 509;

// Cell layout: header word = KIND | ref count << 8 | id << 32, then one
// u32 reference per slot, then payload bytes up to the requested size.

#[derive(Arbitrary, Debug)]
enum Op {
    /// A small cell (at most `LARGE_CELL` bytes) with `refs % 9` reference
    /// slots, rooted or not.
    Small { size: u16, refs: u8, root: bool },
    /// A cell bigger than `LARGE_CELL`: its own chunk run, up to about
    /// three chunks long.
    Large { extra: u16, refs: u8, root: bool },
    /// Stores a reference to `cells[to]` (or null) in slot `slot` of
    /// `cells[from]`.
    SetRef { from: u8, slot: u8, to: Option<u8> },
    /// Adds or removes `cells[a]` from the roots.
    ToggleRoot(u8),
    /// Rewrites `cells[a]`'s payload with a new pattern.
    Rewrite(u8),
    /// A full collection, then the model check.
    Collect { null_root: bool },
    /// The heap verifier on its own.
    Verify,
}

#[derive(Arbitrary, Debug)]
struct Input {
    poison: bool,
    ops: Vec<Op>,
}

/// A cell as the model knows it.
#[derive(Debug, Clone)]
struct Cell {
    offset: u32,
    /// Requested size.
    size: u32,
    /// Slot size reported by the heap.
    slot: u32,
    id: u32,
    /// Model indices of the cells referenced, by slot (`None` = null).
    refs: Vec<Option<u32>>,
    /// Changed by `Rewrite`; the payload pattern depends on it.
    generation: u8,
    rooted: bool,
}

struct Tracer;

impl Trace for Tracer {
    fn trace(&self, cage: &Cage, cell: u32, size: u32, edges: &mut Vec<u32>) {
        let header = cage.read_u64(cell);
        assert_eq!(header as u8, KIND, "traced a cell that isn't a fuzz cell");
        let n = (header >> 8) as u8 as u32;
        assert!(n <= MAX_REFS && 8 + 4 * n <= size, "bad ref count {n}");
        for i in 0..n {
            edges.push(cage.read_u32(cell + 8 + 4 * i));
        }
    }
}

/// The payload byte at `i` (counted from the cell start) of a cell.
fn pattern(id: u32, generation: u8, i: u32) -> u8 {
    let x = id
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(i.wrapping_mul(0x85eb_ca6b))
        .wrapping_add(u32::from(generation).wrapping_mul(0xc2b2_ae35));
    (x ^ (x >> 15)) as u8
}

/// The slot size the heap should give a cell of `size` bytes.
fn expected_slot(size: u32) -> u32 {
    let rounded = size.next_multiple_of(CELL_ALIGN);
    if rounded <= LARGE_CELL {
        *SIZE_CLASSES
            .iter()
            .find(|&&c| c >= rounded)
            .expect("a size class fits")
    } else {
        rounded
    }
}

/// Offsets of the payload bytes to check: all of them for small cells, a
/// sample for large ones.
fn payload_offsets(cell: &Cell) -> impl Iterator<Item = u32> {
    let start = 8 + 4 * cell.refs.len() as u32;
    let end = cell.size;
    let step = if cell.size > LARGE_CELL {
        LARGE_STRIDE
    } else {
        1
    };
    (start..end)
        .step_by(step as usize)
        .chain((end > start).then_some(end - 1))
}

fn write_payload(heap: &Heap, cell: &Cell) {
    let start = 8 + 4 * cell.refs.len() as u32;
    if cell.size > start {
        let bytes: Vec<u8> = (start..cell.size)
            .map(|i| pattern(cell.id, cell.generation, i))
            .collect();
        heap.write_bytes(cell.offset + start, &bytes);
    }
}

/// Checks that `cell` is live with the header, references and payload
/// the model expects.
fn check_cell(heap: &Heap, cells: &[Cell], cell: &Cell) {
    assert_eq!(
        heap.cell_size(cell.offset),
        Some(cell.slot),
        "cell {} at {:#x} is not live with its slot size",
        cell.id,
        cell.offset
    );
    let cage = heap.cage();
    let header = cage.read_u64(cell.offset);
    let want = u64::from(KIND) | (cell.refs.len() as u64) << 8 | u64::from(cell.id) << 32;
    assert_eq!(header, want, "cell {} header changed", cell.id);
    for (i, r) in cell.refs.iter().enumerate() {
        let want = r.map_or(0, |m| cells[m as usize].offset);
        assert_eq!(
            cage.read_u32(cell.offset + 8 + 4 * i as u32),
            want,
            "cell {} slot {i} changed",
            cell.id
        );
    }
    for i in payload_offsets(cell) {
        assert_eq!(
            cage.read_u8(cell.offset + i),
            pattern(cell.id, cell.generation, i),
            "cell {} payload byte {i} changed",
            cell.id
        );
    }
}

fn model_allocated(cells: &[Cell]) -> u64 {
    cells.iter().map(|c| u64::from(c.slot)).sum()
}

fn roots(cells: &[Cell], null_root: bool) -> Vec<u32> {
    let mut r: Vec<u32> = cells
        .iter()
        .filter(|c| c.rooted)
        .map(|c| c.offset)
        .collect();
    if null_root {
        r.push(0);
    }
    r
}

/// Allocates a cell of `size` bytes with `nrefs` slots and checks what
/// the allocator handed out. `None` when the cage is full.
fn alloc(
    heap: &mut Heap,
    cells: &[Cell],
    id: u32,
    size: u32,
    nrefs: u32,
    rooted: bool,
) -> Option<Cell> {
    let offset = match heap.alloc(size) {
        Ok(o) => o,
        Err(AllocError::OutOfMemory { .. }) => return None,
        Err(e) => panic!("allocating {size} bytes failed: {e}"),
    };
    assert_eq!(offset % CELL_ALIGN, 0, "misaligned cell {offset:#x}");
    assert!(offset >= NULL_REGION, "cell {offset:#x} in the null region");
    let slot = heap.cell_size(offset).expect("a new cell is live");
    assert_eq!(slot, expected_slot(size), "slot size for {size} bytes");
    let end = u64::from(offset) + u64::from(slot);
    for c in cells {
        let c_end = u64::from(c.offset) + u64::from(c.slot);
        assert!(
            end <= u64::from(c.offset) || c_end <= u64::from(offset),
            "new cell {offset:#x}+{slot} overlaps cell {} at {:#x}+{}",
            c.id,
            c.offset,
            c.slot
        );
    }
    let cage = heap.cage();
    let step = if size > LARGE_CELL { LARGE_STRIDE } else { 1 };
    for i in (0..size)
        .step_by(step as usize)
        .chain(std::iter::once(size - 1))
    {
        assert_eq!(cage.read_u8(offset + i), 0, "new cell byte {i} is not zero");
    }
    let cell = Cell {
        offset,
        size,
        slot,
        id,
        refs: vec![None; nrefs as usize],
        generation: 0,
        rooted,
    };
    heap.write_u64(
        offset,
        u64::from(KIND) | u64::from(nrefs) << 8 | u64::from(id) << 32,
    );
    write_payload(heap, &cell);
    Some(cell)
}

/// Collects, then checks the heap against the model and drops the cells
/// the model can no longer reach.
fn collect(heap: &mut Heap, cells: &mut Vec<Cell>, null_root: bool) {
    let stats = heap.collect(roots(cells, null_root), &Tracer);
    let mut reached = vec![false; cells.len()];
    let mut stack: Vec<usize> = (0..cells.len()).filter(|&i| cells[i].rooted).collect();
    while let Some(i) = stack.pop() {
        if std::mem::replace(&mut reached[i], true) {
            continue;
        }
        stack.extend(cells[i].refs.iter().flatten().map(|&m| m as usize));
    }
    let (mut live, mut freed) = (0u64, 0u64);
    for (i, c) in cells.iter().enumerate() {
        if reached[i] {
            live += u64::from(c.slot);
            check_cell(heap, cells, c);
        } else {
            freed += u64::from(c.slot);
            assert!(
                !heap.is_live_cell(c.offset),
                "unreachable cell {} at {:#x} survived",
                c.id,
                c.offset
            );
            if c.slot <= LARGE_CELL {
                assert_eq!(heap.cage().read_u8(c.offset), FREED_KIND);
            }
        }
    }
    assert_eq!(stats.live_bytes, live, "live bytes");
    assert_eq!(stats.freed_bytes, freed, "freed bytes");
    assert_eq!(
        heap.allocated_bytes(),
        live,
        "allocated bytes after collect"
    );
    // Renumber the survivors' references.
    let mut new_index = vec![u32::MAX; cells.len()];
    let mut n = 0;
    for (i, &r) in reached.iter().enumerate() {
        if r {
            new_index[i] = n;
            n += 1;
        }
    }
    let old = std::mem::take(cells);
    for (i, mut c) in old.into_iter().enumerate() {
        if reached[i] {
            for r in c.refs.iter_mut().flatten() {
                *r = new_index[*r as usize];
                assert_ne!(*r, u32::MAX, "a reached cell references a dropped one");
            }
            cells.push(c);
        }
    }
}

fuzz_target!(|input: Input| {
    let cage = Cage::new(CAGE_CHUNKS * u64::from(CHUNK_SIZE)).expect("reserve a cage");
    let mut heap = Heap::from_cage(
        cage,
        HeapOptions {
            poison: input.poison,
            verify: true,
        },
    );
    let mut cells: Vec<Cell> = Vec::new();
    let mut next_id = 1u32;
    for op in input.ops.iter().take(MAX_OPS) {
        let pick = |i: u8, n: usize| usize::from(i) % n;
        match *op {
            Op::Small { size, refs, root }
            | Op::Large {
                extra: size,
                refs,
                root,
            } => {
                if cells.len() >= MAX_CELLS {
                    continue;
                }
                let nrefs = u32::from(refs) % (MAX_REFS + 1);
                let min = 8 + 4 * nrefs;
                let size = match op {
                    Op::Small { .. } => (u32::from(size) % LARGE_CELL + 1).max(min),
                    _ => LARGE_CELL + 1 + u32::from(size) * 11,
                };
                if let Some(c) = alloc(&mut heap, &cells, next_id, size, nrefs, root) {
                    cells.push(c);
                    next_id += 1;
                }
            }
            Op::SetRef { from, slot, to } => {
                if cells.is_empty() {
                    continue;
                }
                let a = pick(from, cells.len());
                let n = cells[a].refs.len();
                if n == 0 {
                    continue;
                }
                let s = pick(slot, n);
                let target = to.map(|t| pick(t, cells.len()));
                let value = target.map_or(0, |t| cells[t].offset);
                heap.write_u32(cells[a].offset + 8 + 4 * s as u32, value);
                cells[a].refs[s] = target.map(|t| t as u32);
            }
            Op::ToggleRoot(a) => {
                if !cells.is_empty() {
                    let a = pick(a, cells.len());
                    cells[a].rooted = !cells[a].rooted;
                }
            }
            Op::Rewrite(a) => {
                if !cells.is_empty() {
                    let a = pick(a, cells.len());
                    cells[a].generation = cells[a].generation.wrapping_add(1);
                    write_payload(&heap, &cells[a]);
                }
            }
            Op::Collect { null_root } => collect(&mut heap, &mut cells, null_root),
            Op::Verify => heap.verify(roots(&cells, false), &Tracer),
        }
        assert_eq!(
            heap.allocated_bytes(),
            model_allocated(&cells),
            "allocated bytes"
        );
    }
    // Every cell still in the model must be intact before the final
    // collections.
    for c in &cells {
        check_cell(&heap, &cells, c);
    }
    collect(&mut heap, &mut cells, false);
    // Nothing rooted: everything goes.
    for c in &mut cells {
        c.rooted = false;
    }
    collect(&mut heap, &mut cells, true);
    assert!(cells.is_empty());
    assert_eq!(heap.allocated_bytes(), 0);
    heap.verify(std::iter::empty(), &Tracer);
});
