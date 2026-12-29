// The iterator protocol through the constructs FerroJS runs without
// for-of: spread, array destructuring, yield* and hand-driven iterators.
// GetIterator, the order of `next`/`done`/`value` reads, and IteratorClose
// when a destructuring pattern stops early or its initializer throws.
// tests/diff/control/iterators.js covers the same protocol through for-of.
const log = [];
function note(s) {
  log.push(s);
}
function flush(label) {
  print(label + ': ' + log.join(' '));
  log.length = 0;
}

// An iterable that records every protocol step it sees.
function traced(name, count, opts) {
  opts = opts || {};
  return {
    [Symbol.iterator]() {
      note(name + '.@@iterator');
      let i = 0;
      return {
        get next() {
          note(name + '.get-next');
          return function () {
            note(name + '.next(' + arguments.length + ')');
            i++;
            const done = i > count;
            const v = i * 10;
            return {
              get done() {
                note(name + '.done');
                return done;
              },
              get value() {
                note(name + '.value');
                return v;
              },
            };
          };
        },
        get return() {
          note(name + '.get-return');
          if (opts.noReturn) return undefined;
          return function () {
            note(name + '.return(' + arguments.length + ')');
            if (opts.returnThrows) throw new Error('from return');
            if (opts.returnPrimitive) return 42;
            return {};
          };
        },
      };
    },
  };
}


// Spread: reads every step, never closes on exhaustion.
{
  const arr = [...traced('s', 3)];
  note('[' + arr.join(',') + ']');
  flush('spread');
  const count = function count() {
    return arguments.length;
  }
  note('args ' + count(...traced('sa', 2), 'x'));
  flush('spread-args');
}

// Array destructuring: closes when the pattern stops early, not when the
// iterator ran out, and not when a rest element drains it.
{
  const [p] = traced('d1', 3);
  note('p=' + p);
  flush('destructure-short');
  const [q, r, s, t] = traced('d2', 2);
  note('q=' + q + ' t=' + t);
  flush('destructure-long');
  const [first, ...rest] = traced('d3', 3);
  note('first=' + first + ' rest=' + rest.join(','));
  flush('destructure-rest');
  const [, , ] = traced('d4', 5);
  flush('destructure-holes');
  const [] = traced('d5', 5);
  flush('destructure-empty');
}
// A default initializer that throws closes the iterator.
{
  try {
    const [a = (() => {
      throw new TypeError('init');
    })()] = traced('d6', 0);
  } catch (e) {
    note('caught ' + e.name);
  }
  flush('destructure-init-throws');
}
// Assignment destructuring: a target that throws closes the iterator, and
// targets are evaluated before the step that fills them.
{
  const o = {
    set bad(v) {
      note('set bad ' + v);
      throw new RangeError('setter');
    },
  };
  try {
    [o.bad, o.never] = traced('d7', 3);
  } catch (e) {
    note('caught ' + e.name);
  }
  flush('assign-target-throws');
  let a, b;
  const order = {};
  [order[(note('key a'), 'a')], order[(note('key b'), 'b')]] = traced('d8', 3);
  note(order.a + ',' + order.b);
  flush('assign-target-order');
  [a, b] = [1];
  print('assign short: ' + a + ',' + b);
}
// Nested patterns open nested iterators and close the inner one first.
{
  const [[x], y] = [traced('n1', 3), 'y'];
  note('x=' + x + ' y=' + y);
  flush('nested');
}

// Errors from the protocol itself.
function attempt(label, fn) {
  try {
    fn();
    print(label + ': ok');
  } catch (e) {
    print(label + ': ' + e.name);
  }
}
attempt('not-iterable', () => [...{}]);
attempt('iterator-not-object', () => [...{ [Symbol.iterator]: () => 1 }]);
attempt('next-result-not-object', () => [...{ [Symbol.iterator]: () => ({ next: () => 7 }) }]);
attempt('next-not-callable', () => [...{ [Symbol.iterator]: () => ({ next: 1 }) }]);
attempt('iterator-method-not-callable', () => [...{ [Symbol.iterator]: 3 }]);
attempt('spread-null', () => [...null]);
attempt('destructure-undefined', () => {
  const [z] = undefined;
});
attempt('destructure-number', () => {
  const [z] = 5;
});
// An error from next() or from the `done` getter does not close.
{
  let closed = false;
  const make = (next) => ({
    [Symbol.iterator]() {
      return {
        next,
        return() {
          closed = true;
          return {};
        },
      };
    },
  });
  attempt('next-throws', () => {
    const [z] = make(() => {
      throw new SyntaxError('next');
    });
  });
  print('next-throws closed: ' + closed);
  attempt('done-throws', () => {
    const [z] = make(() => ({
      get done() {
        throw new EvalError('done');
      },
    }));
  });
  print('done-throws closed: ' + closed);
  attempt('value-throws', () => {
    const [z] = make(() => ({
      done: false,
      get value() {
        throw new URIError('value');
      },
    }));
  });
  print('value-throws closed: ' + closed);
}
// When return() misbehaves after a pattern stops early.
attempt('return-throws', () => {
  const [p] = traced('e1', 3, { returnThrows: true });
});
flush('return-throws log');
attempt('return-primitive', () => {
  const [p] = traced('e2', 3, { returnPrimitive: true });
});
flush('return-primitive log');
attempt('no-return', () => {
  const [p] = traced('e3', 3, { noReturn: true });
});
flush('no-return log');

// Generators driven as iterables.
{
  const gen = function* gen() {
    try {
      yield 1;
      yield 2;
      yield 3;
    } finally {
      note('gen finally');
    }
  }
  const [one, two] = gen();
  note('got ' + one + ',' + two);
  flush('generator-destructure');
  note([...gen()].join(','));
  flush('generator-spread');

  // A yield inside finally during return() keeps the generator suspended.
  const stubborn = function* stubborn() {
    try {
      yield 'a';
    } finally {
      yield 'cleanup';
      note('after cleanup');
    }
  }
  const g = stubborn();
  note(JSON.stringify(g.next()));
  note(JSON.stringify(g.return('r')));
  note(JSON.stringify(g.next()));
  note(JSON.stringify(g.next()));
  flush('generator-return-yields');

  // A generator that is its own iterator.
  const self = gen();
  note(String(self[Symbol.iterator]() === self));
  flush('generator-self');
}

// yield* forwards next, return and throw to the inner iterator.
{
  const inner = {
    [Symbol.iterator]() {
      let i = 0;
      return {
        next(v) {
          note('inner.next(' + v + ')');
          i++;
          return { done: i > 3, value: 'i' + i };
        },
        return(v) {
          note('inner.return(' + v + ')');
          return { done: true, value: 'ret-' + v };
        },
        throw(e) {
          note('inner.throw(' + e + ')');
          return { done: true, value: 'thrown-' + e };
        },
      };
    },
  };
  const outer = function* outer() {
    const r = yield* inner;
    note('yield* result ' + r);
    return 'outer-done';
  }
  let g = outer();
  note(JSON.stringify(g.next('ignored')));
  note(JSON.stringify(g.next('x')));
  note(JSON.stringify(g.next('y')));
  note(JSON.stringify(g.next('z')));
  flush('delegate-next');

  g = outer();
  g.next();
  note(JSON.stringify(g.return('stop')));
  note(JSON.stringify(g.next()));
  flush('delegate-return');

  g = outer();
  g.next();
  note(JSON.stringify(g.throw('boom')));
  flush('delegate-throw');

  // An inner iterator without throw(): yield* closes it, then throws a
  // TypeError into the outer generator.
  const noThrow = {
    [Symbol.iterator]() {
      return {
        next() {
          return { done: false, value: 'nt' };
        },
        return() {
          note('noThrow.return');
          return {};
        },
      };
    },
  };
  const outer2 = function* outer2() {
    try {
      yield* noThrow;
    } catch (e) {
      note('outer2 caught ' + e.name);
      return 'handled';
    }
  }
  g = outer2();
  g.next();
  note(JSON.stringify(g.throw('x')));
  flush('delegate-no-throw');

  // yield* over a string and an array.
  const chars = function* chars() {
    yield* ['a', 'b'];
    yield* (function* () {
      yield 'g';
    })();
    yield* [1, [2]];
  }
  note([...chars()].map(String).join('|'));
  flush('delegate-builtins');
}

// Array.prototype[Symbol.iterator] is the same function as values(), and an
// array iterator keeps reporting done once finished.
{
  print('values is @@iterator: ' + (Array.prototype[Symbol.iterator] === Array.prototype.values));
  const it = [7][Symbol.iterator]();
  const steps = [it.next(), it.next(), it.next()].map((r) => r.value + '/' + r.done);
  print('array iterator: ' + steps.join(' '));
  const ai = it[Symbol.iterator]();
  print('array iterator is iterable: ' + (ai === it));
}

// A user iterator on an array instance overrides the built-in one.
{
  const arr = [1, 2, 3];
  arr[Symbol.iterator] = function* () {
    yield 'custom';
  };
  print('override: ' + [...arr].join(',') + ' len=' + arr.length);
}

// Spreading a string goes by code point.
{
  const s = 'a\u{1F600}b\u{10000}c';
  print('string code points: ' + [...s].map((ch) => ch.length).join(','));
  print('string spread length: ' + [...s].length + ' of ' + s.length);
}

// A hand-driven array iterator reads length live.
{
  const arr = [1, 2];
  const it = arr[Symbol.iterator]();
  const seen = [];
  for (let r = it.next(); !r.done; r = it.next()) {
    seen.push(r.value);
    if (arr.length < 5) arr.push(r.value * 10);
  }
  print('live array: ' + seen.join(','));
  print('holes: ' + [...[, 'x', ,]].map(String).join(','));
  const shrink = [1, 2, 3, 4];
  const si = shrink[Symbol.iterator]();
  const first = si.next().value;
  shrink.length = 1;
  const after = si.next();
  shrink.push(9, 9);
  print('shrunk: ' + first + ' ' + after.done + ' then ' + si.next().done);
}
