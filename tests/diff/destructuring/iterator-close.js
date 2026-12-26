// Array destructuring and the iterator protocol: when IteratorClose runs
// and which completion wins (ECMAScript 8.6.2, 7.4.11).
function show(...a) {
  let s = '';
  for (let i = 0; i < a.length; i++) s += (i ? ' ' : '') + String(a[i]);
  print(s);
}
function counter(limit, opts = {}) {
  const st = { nexts: 0, returns: 0, returnArgs: -1 };
  st.iterable = {
    [Symbol.iterator]() {
      let i = 0;
      const it = {
        next() {
          st.nexts++;
          if (opts.throwNext && i === opts.throwNext) throw 'next threw';
          return i < limit ? { value: i++, done: false } : { value: 'end', done: true };
        },
      };
      if (!opts.noReturn) {
        it.return = function () {
          st.returns++;
          st.returnArgs = arguments.length;
          if (opts.throwReturn) throw 'return threw';
          return opts.badReturn ? 7 : {};
        };
      }
      return it;
    },
  };
  return st;
}

// Wraps a counter so its first value is undefined (to trigger defaults).
function undefinedFirst(st) {
  return {
    [Symbol.iterator]() {
      const inner = st.iterable[Symbol.iterator]();
      return {
        next() {
          const r = inner.next();
          return { value: undefined, done: r.done };
        },
        return() {
          return inner.return();
        },
      };
    },
  };
}

// Fewer targets than values: the iterator is closed once, with no arguments.
{
  const st = counter(5);
  const [a, b] = st.iterable;
  show('short', a, b, st.nexts, st.returns, st.returnArgs);
}

// More targets than values: the iterator finishes, so return is not called.
{
  const st = counter(1);
  const [a, b, c] = st.iterable;
  show('long', a, b, c, st.nexts, st.returns);
}

// Exactly as many targets as values: one step short of done, so closed.
{
  const st = counter(2);
  const [a, b] = st.iterable;
  show('exact', a, b, st.nexts, st.returns);
}

// Elisions step the iterator; a trailing elision does too.
{
  const st = counter(5);
  const [, , c, ,] = st.iterable;
  show('elision', c, st.nexts, st.returns);
}

// An empty pattern still gets the iterator and closes it without a step.
{
  const st = counter(5);
  const [] = st.iterable;
  show('empty', st.nexts, st.returns);
}

// A rest element drains the iterator: no return call.
{
  const st = counter(4);
  const [a, ...rest] = st.iterable;
  show('rest', a, rest.join('/'), st.nexts, st.returns);
}

// A throwing default closes an unfinished iterator; the default's error
// wins. If the iterator already finished, there is nothing to close.
{
  const open = counter(3);
  try {
    const [a = (() => {
      throw 'default threw';
    })()] = undefinedFirst(open);
  } catch (e) {
    show('default open', e, open.returns);
  }
  const done = counter(1);
  try {
    const [a, b = (() => {
      throw 'default threw';
    })()] = done.iterable;
  } catch (e) {
    show('default done', e, done.nexts, done.returns);
  }
}

// A throwing next does not close the iterator.
{
  const st = counter(5, { throwNext: 1 });
  try {
    const [a, b] = st.iterable;
  } catch (e) {
    show('next', e, st.returns);
  }
}

// A throwing setter on an assignment target closes the iterator, and the
// setter's error wins over an error from return.
{
  const st = counter(5, { throwReturn: true });
  const o = {
    set x(v) {
      throw 'setter threw ' + v;
    },
  };
  try {
    [o.x] = st.iterable;
  } catch (e) {
    show('setter', e, st.returns);
  }
}

// Normal completion: an error from return propagates.
{
  const st = counter(5, { throwReturn: true });
  try {
    const [a] = st.iterable;
  } catch (e) {
    show('return threw', e, st.returns);
  }
}

// Normal completion: a non-object from return is a TypeError.
{
  const st = counter(5, { badReturn: true });
  try {
    const [a] = st.iterable;
    show('no error', a);
  } catch (e) {
    show('bad return', e instanceof TypeError, st.returns);
  }
}

// Throw completion: a non-object from return is ignored.
{
  const st = counter(5, { badReturn: true });
  try {
    const [a = (() => {
      throw 'first';
    })()] = (function* () {
      yield undefined;
      yield 1;
    })();
    show('no error', a);
  } catch (e) {
    show('throw wins', e);
  }
  try {
    const o = {
      set y(v) {
        throw 'setter';
      },
    };
    [o.y] = st.iterable;
  } catch (e) {
    show('throw wins 2', e, st.returns);
  }
}

// No return method: nothing to close.
{
  const st = counter(5, { noReturn: true });
  const [a] = st.iterable;
  show('no return', a, st.nexts);
}

// Generators are closed: their finally blocks run.
{
  let fin = 0;
  const g = function* g() {
    try {
      yield 1;
      yield 2;
      yield 3;
    } finally {
      fin++;
    }
  };
  const [x] = g();
  show('generator', x, fin);
  const [p, q, r, s] = g();
  show('generator done', p, q, r, s, fin);
}

// Nested array patterns close the inner iterator before the outer one.
{
  const order = [];
  const tagged = function tagged(name, values) {
    return {
      [Symbol.iterator]() {
        let i = 0;
        return {
          next() {
            return { value: values[i++], done: i > values.length };
          },
          return() {
            order.push(name);
            return {};
          },
        };
      },
    };
  };
  const [[a]] = tagged('outer', [tagged('inner', [1, 2]), 9]);
  show('nested', a, order.join(','));
}
