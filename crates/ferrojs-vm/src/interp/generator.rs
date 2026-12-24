//! Generator objects and suspended frames (task 1.12f, D-097).
//!
//! A generator object is an ordinary object with the
//! [`object::GENERATOR`] flag and an internal word: the environment cell
//! its frame is saved in (low half, traced; 0 once it is done) and its
//! \[\[GeneratorState\]\] (high half).
//!
//! Calling a generator function runs its parameter initialization in an
//! ordinary frame; `GeneratorStart` then makes the generator object and
//! an environment cell big enough for the frame (header and registers),
//! saves the frame into it and returns the generator object. Resuming
//! (`next`, `return`, `throw`) copies the frame back to the top of the
//! frame stack as an entry frame and runs it in a nested dispatch loop
//! (like [`Interp::call_value`], D-070) until it yields (`Yield` saves
//! it again, into the same cell), returns or throws. A frame is saved
//! only while its generator is suspended; while it runs it lives on the
//! frame stack, so nothing about frames changes.
//!
//! The saved cell's slot 0 is the pc of the instruction that suspended
//! (`GeneratorStart` or `Yield`); slots 1.. are the frame's slots, raw.
//! Arguments past the declared parameters are not saved: only the
//! parameter initialization reads them (rest parameters, the arguments
//! object), and it runs before `GeneratorStart`.

use ferrojs_bytecode::Instruction;

use crate::builtins::props::{self, PropKey};

use super::*;

/// \[\[GeneratorState\]\] (§27.5.2): suspended-start.
const START: u32 = 0;
/// Suspended-yield.
const YIELD: u32 = 1;
/// Executing.
const RUNNING: u32 = 2;
/// Completed.
const DONE: u32 = 3;

/// How a generator is resumed (the value a `Yield`'s `mode` register
/// gets).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Resume {
    Next = 0,
    Return = 1,
    Throw = 2,
}

impl Interp<'_, '_> {
    /// Generator object `v`'s cell, if `v` is a generator object.
    pub(crate) fn generator_cell(&self, v: Value) -> Option<Gc<'_, Object>> {
        let nogc = self.s.nogc();
        let o = cell_of::<Object>(nogc, v, CellKind::Object)?;
        object::is_generator_header(nogc.read_u64(o, 0)).then_some(o)
    }

    /// Generator `v`'s state and saved-frame cell.
    fn generator_word(&self, v: Value) -> (u32, Option<Gc<'_, EnvCell>>) {
        let nogc = self.s.nogc();
        let o = self.generator_cell(v).expect("a generator object");
        let word = object::internal_word(nogc, o);
        (nogc.read_u32(o, word + 4), nogc.read_ref(o, word))
    }

    fn set_generator_state(&self, v: Value, state: u32) {
        let nogc = self.s.nogc();
        let o = self.generator_cell(v).expect("a generator object");
        let word = object::internal_word(nogc, o);
        nogc.write_u32(o, word + 4, state);
        if state == DONE {
            // Nothing will resume it: let its frame go.
            nogc.write_ref::<Object, EnvCell>(o, word, None);
        }
    }

    /// The slots a generator frame saves: its header and registers.
    fn saved_slots(&self) -> u32 {
        HEADER + self.template().limits.registers
    }

    /// `GeneratorStart` (EvaluateGeneratorBody steps 2-3, §15.5.2): a new
    /// generator object whose prototype is the running function's
    /// `prototype` if that is an object, else %GeneratorPrototype%, with
    /// an environment cell to save the frame in. The dispatch loop saves
    /// the frame and returns it ([`Interp::suspend`]).
    pub(super) fn generator_start(&mut self) -> Completion {
        let callee = Value::from_bits_checked(self.slot(CALLEE)).expect("callee");
        let Some(gens) = self.intrinsics.generators.as_ref() else {
            return self.fail();
        };
        let fallback = gens.prototype.get(self.s.nogc()).offset();
        // Step 2. OrdinaryCreateFromConstructor(functionObject,
        // "%GeneratorFunction.prototype.prototype%"); the function's
        // `prototype` is a data property, so no code runs.
        let g = self.create_from_constructor_or(callee, fallback, object::GENERATOR, 0)?;
        self.add_frame_cell(g, START)?;
        Ok(g)
    }

    /// Gives new generator object `g` its saved-frame cell, sized for the
    /// running frame, and state `state`.
    fn add_frame_cell(&mut self, g: Value, state: u32) -> Result<(), Thrown> {
        let count = 1 + self.saved_slots();
        // The generator stays in a temporary while its cell is made.
        let mark = self.temps_mark();
        self.push_temp(g)?;
        let made = self.s.scope(|n| -> Result<(), ferrojs_core::AllocError> {
            let size = u32::try_from(8 * u64::from(count))
                .ok()
                .and_then(|b| b.checked_add(ENV_SLOTS))
                .ok_or(ferrojs_core::AllocError::BadSize(u64::from(count)))?;
            let e = n.alloc::<EnvCell>(size)?.bind(n.nogc());
            let nogc = n.nogc();
            init_env(nogc, e, count, None);
            let o = cell_of::<Object>(nogc, g, CellKind::Object).expect("just made");
            let word = object::internal_word(nogc, o);
            nogc.write_ref(o, word, Some(e));
            nogc.write_u32(o, word + 4, state);
            Ok(())
        });
        self.pop_temps(mark);
        match made {
            Ok(()) => Ok(()),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// `Flow::Suspend` from the instruction at `pc` of
    /// `code`: saves the frame into its generator and gives the value the
    /// frame returns: the generator (`GeneratorStart`) or the yielded
    /// iterator result (`Yield`).
    pub(super) fn suspend(&mut self, code: &[u8], pc: usize) -> Completion {
        let (insn, _) = decode(code, pc).expect("verified bytecode decodes");
        let (gen, value, state) = match insn {
            Instruction::GeneratorStart(o) => (self.reg(o.gen), self.reg(o.gen), START),
            Instruction::Yield(o) => (self.reg(o.gen), self.reg(o.value), YIELD),
            // An async function's frame returns its promise (only its
            // first part has a caller to see it).
            Instruction::Await(o) => (self.reg(o.gen), self.reg(o.promise), YIELD),
            _ => unreachable!("only GeneratorStart, Yield and Await suspend"),
        };
        // Bytecode the compiler didn't make could name anything as the
        // generator: it must be a running (or just made) generator whose
        // cell fits this frame.
        let n = self.saved_slots();
        let fits = self.generator_cell(gen).is_some() && {
            let (st, cell) = self.generator_word(gen);
            let expected = if state == START { START } else { RUNNING };
            st == expected
                && cell.is_some_and(|e| (self.s.nogc().read_u64(e, 0) >> 32) as u32 == n + 1)
        };
        if !fits {
            return self.fail();
        }
        let nogc = self.s.nogc();
        let (_, cell) = self.generator_word(gen);
        let e = cell.expect("checked");
        let put = |i: u32, bits: u64| {
            let referent = value_ref(bits).and_then(|r| nogc.handle::<()>(r));
            nogc.write_value_bits(e, ENV_SLOTS + 8 * i, bits, referent);
        };
        put(0, Value::number(pc as f64).to_bits());
        let params = self.template().params;
        for i in 0..n {
            let mut bits = self.stack.get(self.fp + i);
            if i == ARGC {
                // The extra arguments aren't saved.
                bits = u64::from((bits as u32).min(params));
            }
            put(1 + i, bits);
        }
        self.set_generator_state(gen, state);
        Ok(value)
    }

    /// GeneratorResume and GeneratorResumeAbrupt (§27.5.3.3-4) of
    /// generator `gen` (validated by the caller, and reachable) with
    /// `value`: the iterator result, or the throw.
    pub(crate) fn generator_resume(
        &mut self,
        gen: Value,
        mode: Resume,
        value: Value,
    ) -> Completion {
        let (state, _) = self.generator_word(gen);
        // GeneratorValidate step 4: an executing generator is a TypeError.
        if state == RUNNING {
            return Err(self.throw_error(ErrorType::Type, "the generator is already running"));
        }
        // GeneratorResumeAbrupt step 2: an abrupt resume of a generator
        // that hasn't started completes it without running it.
        if state == START && mode != Resume::Next {
            self.set_generator_state(gen, DONE);
        }
        if state == DONE || (state == START && mode != Resume::Next) {
            return match mode {
                // GeneratorResume step 2 / GeneratorResumeAbrupt step 3.
                Resume::Next => {
                    builtins::iterator::create_iter_result(self, Value::UNDEFINED, true)
                }
                Resume::Return => builtins::iterator::create_iter_result(self, value, true),
                Resume::Throw => {
                    self.stack.put(0, value.to_bits());
                    self.last_error = None;
                    Err(Thrown)
                }
            };
        }
        match self.resume_frame(gen, mode, value)? {
            // It yielded: the iterator result is the answer.
            (v, true) => Ok(v),
            // It returned: { value, done: true }.
            (v, false) => {
                let mark = self.temps_mark();
                let r = match self.push_temp(v) {
                    Ok(_) => builtins::iterator::create_iter_result(self, v, true),
                    Err(t) => Err(t),
                };
                self.pop_temps(mark);
                r
            }
        }
    }

    /// Resumes suspended (suspended-yield, or suspended-start for `next`)
    /// generator or async function `gen` with `value` and `mode`: the
    /// value its frame returned or suspended with, and whether it
    /// suspended again. A frame that returns or throws completes it.
    fn resume_frame(
        &mut self,
        gen: Value,
        mode: Resume,
        value: Value,
    ) -> Result<(Value, bool), Thrown> {
        let (_, cell) = self.generator_word(gen);
        let e = cell.expect("a suspended generator has a frame");
        let n = ((self.s.nogc().read_u64(e, 0) >> 32) as u32).saturating_sub(1);
        let top = self.stack.top.get();
        if self.depth >= MAX_NATIVE_DEPTH
            || u64::from(top) + 1 + u64::from(n) + u64::from(RESERVE)
                > u64::from(self.stack.capacity())
        {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        if let Flow::Throw = self.check_interrupt() {
            return Err(Thrown);
        }
        let (fp, tmpl) = (self.fp, self.tmpl);
        // The generator stays reachable below its frame.
        let mark = self.temps_mark();
        self.push_temp(gen)?;
        // Step 5-9: copy the frame back as an entry frame and run it.
        let frame = self.stack.top.get();
        let (_, cell) = self.generator_word(gen);
        let e = cell.expect("checked");
        let nogc = self.s.nogc();
        let pc = nogc.read_u64(e, ENV_SLOTS);
        let pc = Value::from_bits_checked(pc)
            .and_then(|v| v.as_number())
            .expect("a saved pc") as usize;
        for i in 0..n {
            let bits = nogc.read_u64(e, ENV_SLOTS + 8 * (1 + i));
            self.stack.put(frame + i, bits);
        }
        self.stack.put(frame + CALLER_FP, NO_CALLER);
        self.stack.put(frame + CALL_PC, 0);
        self.stack.put(frame + RETURN_INFO, 0);
        self.fp = frame;
        self.tmpl = self
            .template_of(Value::from_bits_checked(self.slot(CALLEE)).expect("callee"))
            .expect("a generator frame runs a function");
        self.stack.top.set(frame + n);
        debug_assert_eq!(self.frame_end(), frame + n);
        self.set_generator_state(gen, RUNNING);
        let code = self.code();
        let (insn, len) = decode(&code, pc).expect("a saved pc decodes");
        match insn {
            Instruction::Yield(o) => {
                self.set(o.received, value);
                self.set(o.mode, Value::from_i32(mode as i32));
            }
            Instruction::Await(o) => {
                self.set(o.received, value);
                self.set(o.mode, Value::from_i32(mode as i32));
            }
            _ => {}
        }
        self.depth += 1;
        let result = self.run_loop(pc + len);
        self.depth -= 1;
        self.fp = fp;
        self.tmpl = tmpl;
        self.stack.top.set(mark + 1);
        let r = match result {
            Ok(v) if self.generator_word(gen).0 == YIELD => Ok((v, true)),
            Ok(v) => {
                self.set_generator_state(gen, DONE);
                Ok((v, false))
            }
            Err(Thrown) => {
                self.set_generator_state(gen, DONE);
                Err(Thrown)
            }
        };
        self.pop_temps(mark);
        r
    }

    /// A `RangeError` unless `n` more temporaries fit on the frame stack:
    /// for code that must not fail catchably halfway (settling a promise
    /// once its state is written; review of 1.12g).
    pub(crate) fn reserve_temps(&mut self, n: u32) -> Result<(), Thrown> {
        let top = u64::from(self.stack.top.get());
        if top + u64::from(n) + u64::from(RESERVE) >= u64::from(self.stack.capacity()) {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        Ok(())
    }

    // Async functions (task 1.12g, D-100).

    /// `AsyncStart`: the running async function's frame object (a
    /// generator object no script code sees, already running) and its
    /// promise (NewPromiseCapability(%Promise%): a new promise whose
    /// resolving functions can't be observed).
    pub(super) fn async_start(&mut self) -> Result<(Value, Value), Thrown> {
        let proto = self.intrinsics.object_prototype.get(self.s.nogc()).offset();
        let callee = Value::from_bits_checked(self.slot(CALLEE)).expect("callee");
        let mark = self.temps_mark();
        let r = (|| {
            let promise = builtins::promise::new_intrinsic_promise(self)?;
            self.push_temp(promise)?;
            // The frame object's prototype doesn't matter: nothing sees
            // it. An async function has no `prototype`, so this is
            // Object.prototype unless script code added one.
            let g = self.create_from_constructor_or(callee, proto, object::GENERATOR, 0)?;
            self.push_temp(g)?;
            self.add_frame_cell(g, RUNNING)?;
            Ok((g, promise))
        })();
        self.pop_temps(mark);
        r
    }

    /// The part of Await(`v`) (§27.7.5.3) before the frame is suspended:
    /// steps 2-9. `gen` and `v` are in the frame's registers.
    pub(super) fn await_value(&mut self, gen: Value, v: Value) -> Result<(), Thrown> {
        if self.generator_cell(gen).is_none() || self.generator_word(gen).0 != RUNNING {
            // Bytecode the compiler didn't make.
            return self.fail();
        }
        let mark = self.temps_mark();
        let r = builtins::promise::await_then(self, gen, v);
        self.pop_temps(mark);
        r
    }

    /// `AsyncReturn` / `AsyncReject`: settles `promise` with `v` (Call of
    /// the capability's resolve or reject); `gen` is done.
    pub(super) fn async_finish(
        &mut self,
        gen: Value,
        promise: Value,
        v: Value,
        reject: bool,
    ) -> Result<(), Thrown> {
        if self.generator_cell(gen).is_none() || !builtins::promise::is_promise(self, promise) {
            return self.fail();
        }
        let mark = self.temps_mark();
        let r = builtins::promise::settle_capability(self, promise, v, reject);
        self.pop_temps(mark);
        // Done only once it settled: a caught failure leaves the function
        // running (and its promise settled, so later settles do nothing).
        if r.is_ok() {
            self.set_generator_state(gen, DONE);
        }
        r
    }

    /// Await Fulfilled / Await Rejected Functions (§27.7.5.3 steps 3, 5):
    /// resume async function `gen` (reachable through the caller) with
    /// `v`, as a normal (`Next`) or throw completion.
    pub(crate) fn async_resume(&mut self, gen: Value, mode: Resume, v: Value) -> Completion {
        if self.generator_cell(gen).is_none() || self.generator_word(gen).0 != YIELD {
            return self.fail();
        }
        // The frame settles its promise itself; what it returns (the
        // promise, at the next await or the end) is dropped.
        self.resume_frame(gen, mode, v)?;
        Ok(Value::UNDEFINED)
    }

    /// One turn of the `yield*` loop (§15.5.5 step 7) on the record
    /// (`iter`, `next`), all reachable.
    pub(super) fn yield_star_step(
        &mut self,
        iter: Value,
        next: Value,
        received: Value,
        mode: i32,
    ) -> Result<(Value, i32), Thrown> {
        let mark = self.temps_mark();
        let r = self.yield_star_step_inner(iter, next, received, mode);
        self.pop_temps(mark);
        r
    }

    fn yield_star_step_inner(
        &mut self,
        iter: Value,
        next: Value,
        received: Value,
        mode: i32,
    ) -> Result<(Value, i32), Thrown> {
        let gens = self.intrinsics.generators.as_ref().expect("made");
        let inner = match mode {
            // Step 7.c: a return completion.
            1 => {
                // Step 7.c.ii. Let return be ? GetMethod(iterator, "return").
                let key = gens.return_atom.get(self.s.nogc()).offset();
                let ret = self.get_method(iter, key)?;
                // Step 7.c.iii. If return is undefined, return
                // ReturnCompletion(received.[[Value]]).
                let Some(ret) = ret else {
                    return Ok((received, 2));
                };
                // Step 7.c.iv. innerReturnResult = ? Call(return, iterator,
                // « received.[[Value]] »).
                let inner = self.call_value(ret, iter, &[received])?;
                // Step 7.c.vi. If it is not an Object, throw a TypeError.
                if !matches!(inner.kind(), Kind::Object(_)) {
                    return Err(self.throw_error(
                        ErrorType::Type,
                        "the iterator's return result is not an object",
                    ));
                }
                props::keep(self, inner)?;
                // Step 7.c.vii-viii. If IteratorComplete, return
                // ReturnCompletion(? IteratorValue(innerReturnResult)).
                if self.iter_result_done(inner)? {
                    let v = self.iter_result_value(inner)?;
                    return Ok((v, 2));
                }
                // Step 7.c.ix: yield it.
                return Ok((inner, 0));
            }
            // Step 7.b: a throw completion.
            2 => {
                // Step 7.b.i. Let throw be ? GetMethod(iterator, "throw").
                let key = gens.throw_atom.get(self.s.nogc()).offset();
                match self.get_method(iter, key)? {
                    // Step 7.b.ii.1. innerResult = ? Call(throw, iterator,
                    // « received.[[Value]] »).
                    Some(throw) => self.call_value(throw, iter, &[received])?,
                    None => {
                        // Step 7.b.iii.1-4. No throw method: close the
                        // iterator (a normal completion), then throw a
                        // TypeError.
                        self.iterator_close(iter)?;
                        return Err(
                            self.throw_error(ErrorType::Type, "the iterator has no throw method")
                        );
                    }
                }
            }
            // Step 7.a.i. innerResult = ? Call(iteratorRecord.[[NextMethod]],
            // iteratorRecord.[[Iterator]], « received.[[Value]] »).
            _ => self.call_value(next, iter, &[received])?,
        };
        // Steps 7.a.iii / 7.b.ii.4. If innerResult is not an Object,
        // throw a TypeError.
        if !matches!(inner.kind(), Kind::Object(_)) {
            return Err(self.throw_error(ErrorType::Type, "the iterator result is not an object"));
        }
        props::keep(self, inner)?;
        // Steps 7.a.iv-v / 7.b.ii.5-6. If IteratorComplete, the value of
        // the `yield*` expression is ? IteratorValue(innerResult).
        if self.iter_result_done(inner)? {
            let v = self.iter_result_value(inner)?;
            return Ok((v, 1));
        }
        // Steps 7.a.vi / 7.b.ii.7: yield it as it is.
        Ok((inner, 0))
    }

    /// GetMethod(`v`, key atom `key`) (§7.3.10) of object `v`: `None`
    /// for `undefined` and `null`, a `TypeError` for anything else that
    /// isn't callable.
    fn get_method(&mut self, v: Value, key: u32) -> Result<Option<Value>, Thrown> {
        let m = props::get(self, v, PropKey::Name(key), v)?;
        if m.is_nullish() {
            return Ok(None);
        }
        if !props::is_callable(self, m) {
            return Err(self.throw_error(ErrorType::Type, "the iterator method is not a function"));
        }
        Ok(Some(m))
    }

    /// IteratorComplete(`r`) (§7.4.6): ToBoolean(? Get(r, "done")).
    fn iter_result_done(&mut self, r: Value) -> Result<bool, Thrown> {
        let key = builtins::iterator::cached_atom(self, builtins::iterator::Cached::Done);
        let done = props::get(self, r, PropKey::Name(key), r)?;
        Ok(props::to_boolean(self, done))
    }

    /// IteratorValue(`r`) (§7.4.7): ? Get(r, "value").
    fn iter_result_value(&mut self, r: Value) -> Completion {
        let key = builtins::iterator::cached_atom(self, builtins::iterator::Cached::Value);
        props::get(self, r, PropKey::Name(key), r)
    }
}
