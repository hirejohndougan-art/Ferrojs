//! Array literals, spread and rest parameters in the interpreter (task
//! 1.12b, D-080): what the `NewArray`, `ArrayPush`, `ArrayElide`,
//! `ArraySpread`, `CreateRest` and `…Spread` call ops do.
//!
//! Spread follows the iterator protocol only as far as it can be
//! observed today: there are no symbols yet, so no script can define or
//! replace `Symbol.iterator`. Arrays give their elements by index (holes
//! read through the prototype), strings their code points, and
//! everything else is not iterable. Task 1.12c generalizes
//! [`Interp::array_spread`] once `Symbol.iterator` exists (1.13c).

use ferrojs_bytecode::{CallSite, Completion, ErrorKind, Flow, OpCtx, Thrown};
use ferrojs_core::NoGc;
use ferrojs_value::{HeapRef, Value};

use crate::interp::{cell_of, rooted, Interp};
use crate::{elements, object, CellKind, Object};

/// Steps of a long loop between interrupt checks (D-007).
const INTERRUPT_EVERY: u32 = 1024;

/// Whether `v` or an object on its prototype chain is an array, so that
/// it inherits `Array.prototype`'s properties.
pub(crate) fn inherits_from_array(nogc: NoGc<'_>, v: Value) -> bool {
    let mut cur = cell_of::<Object>(nogc, v, CellKind::Object);
    while let Some(o) = cur {
        if elements::is_array(nogc, o) {
            return true;
        }
        cur = object::prototype(nogc, o);
    }
    false
}

impl Interp<'_, '_> {
    /// ArrayCreate(0) with room for `cap` elements.
    pub(crate) fn new_array(&mut self, cap: u32) -> Completion {
        let tables = &mut *self.tables;
        let intr = self.intrinsics;
        let made = self.s.scope(|n| {
            let proto = n.root(intr.array_prototype.get(n.nogc()));
            elements::new_array_with(n, tables, Some(proto), cap).map(|o| o.bind(n.nogc()).offset())
        });
        match made {
            Ok(o) => Ok(Value::object(HeapRef(o))),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// Appends `v` to array `arr` (CreateDataPropertyOrThrow at its
    /// length). Both must be rooted by the caller (registers are).
    pub(crate) fn array_push(&mut self, arr: Value, v: Value) -> Result<(), Thrown> {
        let nogc = self.s.nogc();
        if cell_of::<Object>(nogc, arr, CellKind::Object)
            .is_some_and(|a| elements::append_in_place(nogc, a, v))
        {
            return Ok(());
        }
        let done = self.s.scope(|n| {
            let nogc = n.nogc();
            let Some(a) = cell_of::<Object>(nogc, arr, CellKind::Object) else {
                return Ok(false);
            };
            let Some(v) = rooted(n, v).filter(|_| elements::is_array(nogc, a)) else {
                return Ok(false);
            };
            let len = elements::length(nogc, a);
            let a = n.root(a);
            elements::set(n, a, len, v)
        });
        match done {
            Ok(true) => Ok(()),
            // Not an array (only bytecode the compiler didn't make), or 2^32 - 1
            // elements already.
            Ok(false) => self.fail(),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// Grows array `arr` by `count` holes.
    pub(crate) fn array_elide(&mut self, arr: Value, count: u32) -> Result<(), Thrown> {
        let nogc = self.s.nogc();
        let grown = cell_of::<Object>(nogc, arr, CellKind::Object)
            .is_some_and(|a| elements::grow_length(nogc, a, count));
        if grown {
            Ok(())
        } else {
            self.fail()
        }
    }

    /// Appends the values of iterating `src` to array `arr`.
    pub(crate) fn array_spread(&mut self, arr: Value, src: Value) -> Result<(), Thrown> {
        if src.is_string() {
            return self.spread_string(arr, src);
        }
        let nogc = self.s.nogc();
        let Some(from) =
            cell_of::<Object>(nogc, src, CellKind::Object).filter(|&o| elements::is_array(nogc, o))
        else {
            return Err(self.error(ErrorKind::NotIterable));
        };
        // %ArrayIteratorPrototype%.next reads the length at each step; no
        // script code runs here, so it can't change.
        let len = elements::length(nogc, from);
        for i in 0..len {
            self.poll(i)?;
            let nogc = self.s.nogc();
            let from = cell_of::<Object>(nogc, src, CellKind::Object).expect("rooted");
            let v = elements::get(nogc, from, i);
            self.array_push(arr, v)?;
        }
        Ok(())
    }

    /// Appends the code points of string `src` (%String.prototype%
    /// [@@iterator]): a surrogate pair is one two-unit string.
    fn spread_string(&mut self, arr: Value, src: Value) -> Result<(), Thrown> {
        let Some(units) = self.units(src) else {
            return self.fail();
        };
        let mut i = 0;
        let mut step = 0;
        while i < units.len() {
            self.poll(step)?;
            step += 1;
            let pair = (0xd800..0xdc00).contains(&units[i])
                && units
                    .get(i + 1)
                    .is_some_and(|u| (0xdc00..0xe000).contains(u));
            let end = i + if pair { 2 } else { 1 };
            let c = self.make_string(&units[i..end])?;
            self.array_push(arr, c)?;
            i = end;
        }
        Ok(())
    }

    /// The interrupt check, every [`INTERRUPT_EVERY`] steps of a loop.
    fn poll(&mut self, step: u32) -> Result<(), Thrown> {
        if step % INTERRUPT_EVERY == INTERRUPT_EVERY - 1 {
            if let Flow::Throw = self.check_interrupt() {
                return Err(Thrown);
            }
        }
        Ok(())
    }

    /// A rest parameter's value: a new array of the arguments past the
    /// declared parameters.
    pub(crate) fn create_rest(&mut self) -> Completion {
        // The arguments stay in the frame, which roots them.
        let args = self.extra_args();
        let tables = &mut *self.tables;
        let intr = self.intrinsics;
        let made = self.s.scope(|n| {
            let proto = n.root(intr.array_prototype.get(n.nogc()));
            let cap = u32::try_from(args.len()).unwrap_or(u32::MAX);
            let a = elements::new_array_with(n, tables, Some(proto), cap)?.bind(n.nogc());
            let a = n.root(a);
            for (i, &v) in args.iter().enumerate() {
                if elements::append_in_place(n.nogc(), a.get(n.nogc()), v) {
                    continue;
                }
                let ok = n.scope(|m| match rooted(m, v) {
                    Some(v) => elements::set(m, a, i as u32, v),
                    None => Ok(false),
                })?;
                if !ok {
                    return Ok(None);
                }
            }
            Ok(Some(a.get(n.nogc()).offset()))
        });
        match made {
            Ok(Some(o)) => Ok(Value::object(HeapRef(o))),
            Ok(None) => self.fail(),
            Err::<_, ferrojs_core::AllocError>(_) => Err(self.out_of_memory()),
        }
    }

    /// How many arguments spread call `site` passes.
    #[cold]
    pub(crate) fn spread_argc(&self, site: &CallSite) -> u32 {
        let nogc = self.s.nogc();
        cell_of::<Object>(nogc, self.reg(site.args), CellKind::Object)
            .map_or(0, |a| elements::length(nogc, a))
    }

    /// The arguments of spread call `site`: its array's elements.
    #[cold]
    pub(crate) fn spread_args(&mut self, site: &CallSite) -> Result<Vec<Value>, Thrown> {
        let nogc = self.s.nogc();
        let arr = cell_of::<Object>(nogc, self.reg(site.args), CellKind::Object)
            .filter(|&a| elements::is_array(nogc, a));
        let Some(arr) = arr else {
            // Only bytecode the compiler didn't make gets here.
            return self.fail();
        };
        let len = elements::length(nogc, arr);
        if len > self.max_args() {
            // Before collecting: the length may be billions of holes.
            return Err(self.error(ErrorKind::StackOverflow));
        }
        Ok((0..len).map(|i| elements::get(nogc, arr, i)).collect())
    }
}
