//! Generators (task 1.12f, D-097): `yield` and `yield*` (ECMA-262
//! §15.5.5, §27.5.3.7 GeneratorYield).
//!
//! A generator function's frame is suspended by the `Yield` op and
//! resumed by `next`, `return` or `throw` with a value and a mode. The
//! code after each `Yield` acts on the mode: `next` continues with the
//! value as the `yield` expression's result, `throw` throws it where the
//! `yield` is (so `catch` and `finally` blocks around it run), and
//! `return` returns it from there (through any `finally` blocks, like a
//! `return` statement).
//!
//! `yield*` is a loop around the `YieldStarStep` op, which makes one
//! call of the inner iterator's `next`, `throw` or `return` method and
//! says whether to yield its result as it is, to finish the expression
//! with a value, or to return a value from the generator.

use super::*;

/// The resume modes the runtime writes into a `Yield`'s `mode` register,
/// and the results of `YieldStarStep`.
const MODE_NEXT: i32 = 0;
const MODE_RETURN: i32 = 1;
/// `YieldStarStep`: the expression's value is ready.
const STEP_DONE: i32 = 1;

impl Gen<'_> {
    /// `yield`, `yield e` or `yield* e`, its value in `dst`.
    pub(super) fn yield_expression(&mut self, y: &YieldExpression<'_>, dst: Reg) -> CResult<()> {
        if self.generator.is_none() {
            // The parser only allows `yield` expressions in generator
            // bodies; in parameters they are an early error.
            return unsupported("`yield` outside a generator body", y.span);
        }
        if y.delegate {
            let arg = y.argument.as_ref().expect("yield* has an operand");
            return self.yield_star(arg, dst);
        }
        let v = self.temp()?;
        match &y.argument {
            Some(e) => self.expr_to(e, v)?,
            None => self.asm.load_undefined(v),
        }
        // GeneratorYield(CreateIterResultObject(value, false)).
        self.asm.create_iter_result(v, v);
        let mode = self.temp()?;
        self.suspend(v, dst, mode)?;
        self.free(mode);
        self.free(v);
        Ok(())
    }

    /// Yields iterator result `value`; when resumed, carries out the
    /// mode: the received value lands in `dst` for `next`, is thrown for
    /// `throw` and returned for `return`.
    fn suspend(&mut self, value: Reg, dst: Reg, mode: Reg) -> CResult<()> {
        let gen = self.generator.expect("checked by the caller");
        self.asm.yield_(gen, value, dst, mode);
        let next = self.asm.new_label();
        let ret = self.asm.new_label();
        // 0 (`next`) is the only falsy mode.
        self.asm.jump_if_false(mode, next);
        let t = self.temp()?;
        self.asm.load_int(t, Imm(MODE_RETURN));
        self.asm.strict_equal(t, mode, t);
        self.asm.jump_if_true(t, ret);
        self.free(t);
        self.asm.throw(dst);
        self.asm.bind(ret);
        self.return_reg(dst)?;
        self.asm.bind(next);
        Ok(())
    }

    /// Returns the value in `r` from the generator, through any open
    /// `finally` blocks, first closing the iterators of the array
    /// patterns around it, innermost first (IteratorClose with a return
    /// completion, §8.6.3, §13.15.5.2). No `try` statement can sit
    /// between an array pattern and a `yield` in its elements, so these
    /// are all inside the innermost `finally`.
    fn return_reg(&mut self, r: Reg) -> CResult<()> {
        let open: Vec<(Reg, Reg)> = self.open_iterators.iter().rev().copied().collect();
        if !open.is_empty() {
            let d = self.temp()?;
            for (iter, done) in open {
                // `done` is set first: if `return` throws, the pattern's
                // handler must not close the iterator again (the throw
                // then closes the outer patterns' iterators).
                self.asm.mov(d, done);
                self.asm.load_true(done);
                self.asm.iterator_close(iter, d);
            }
            self.free(d);
        }
        match self.finallies.last().map(|f| f.value) {
            None => self.emit_ret(r),
            Some(value) => {
                self.asm.mov(value, r);
                self.return_value(value);
            }
        }
        Ok(())
    }

    /// Returns the value in `r` from the function: `Ret`, or in an async
    /// function `AsyncReturn` (resolve its promise, return the promise).
    pub(super) fn emit_ret(&mut self, r: Reg) {
        match self.async_regs {
            Some((gen, promise)) => self.asm.async_return(gen, promise, r),
            None => self.asm.ret(r),
        }
    }

    /// `await e` (§27.7.5.3), its value in `dst`: a rejection throws the
    /// reason where the `await` is.
    pub(super) fn await_expression(&mut self, a: &AwaitExpression<'_>, dst: Reg) -> CResult<()> {
        let Some((gen, promise)) = self.async_regs else {
            // `await` outside an async body (parameters: an early error).
            return unsupported("`await` outside an async function body", a.span);
        };
        let v = self.temp()?;
        self.expr_to(&a.argument, v)?;
        let mode = self.temp()?;
        self.asm.await_(gen, promise, v, dst, mode);
        let next = self.asm.new_label();
        self.asm.jump_if_false(mode, next);
        self.asm.throw(dst);
        self.asm.bind(next);
        self.free(mode);
        self.free(v);
        Ok(())
    }

    /// `yield* e` (§15.5.5), its value in `dst`.
    fn yield_star(&mut self, e: &Expression<'_>, dst: Reg) -> CResult<()> {
        let iter = self.temp()?;
        let next = self.temp()?;
        let received = self.temp()?;
        let mode = self.temp()?;
        let result = self.temp()?;
        // Steps 3-5. iteratorRecord = ? GetIterator(value, sync).
        self.expr_to(e, received)?;
        self.asm.get_iterator(iter, next, received);
        // Step 6. received = NormalCompletion(undefined).
        self.asm.load_undefined(received);
        self.asm.load_int(mode, Imm(MODE_NEXT));
        // Step 7. Repeat: one call of the inner iterator's method.
        let top = self.asm.new_label();
        let yield_ = self.asm.new_label();
        let done = self.asm.new_label();
        self.asm.bind(top);
        self.asm.yield_star_step(result, mode, iter, next, received);
        self.asm.jump_if_false(mode, yield_);
        let t = self.temp()?;
        self.asm.load_int(t, Imm(STEP_DONE));
        self.asm.strict_equal(t, mode, t);
        self.asm.jump_if_true(t, done);
        self.free(t);
        // A `return` the inner iterator finished: ReturnCompletion(value).
        self.return_reg(result)?;
        // received = GeneratorYield(innerResult): the inner result object
        // as it is; the mode goes back into the next turn.
        self.asm.bind(yield_);
        let gen = self.generator.expect("checked by the caller");
        self.asm.yield_(gen, result, received, mode);
        self.asm.jump_loop(top);
        self.asm.bind(done);
        self.asm.mov(dst, result);
        self.free(result);
        self.free(mode);
        self.free(received);
        self.free(next);
        self.free(iter);
        Ok(())
    }
}
