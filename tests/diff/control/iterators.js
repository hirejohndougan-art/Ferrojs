// The iterator protocol as the language drives it: for-of, spread,
// destructuring and yield*. Covers GetIterator, IteratorStep, the order of
// `next`/`done`/`value` reads, and IteratorClose on every way out of a loop
// (break, labeled break, return, throw), including which error wins when
// `return()` itself misbehaves.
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

// Running to completion never calls return().
for (const x of traced('a', 2)) note('body ' + x);
flush('complete');

// break closes the iterator once.
for (const x of traced('b', 5)) {
  note('body ' + x);
  if (x === 20) break;
}
flush('break');

// continue does not close.
for (const x of traced('c', 3)) {
  if (x === 10) continue;
  note('body ' + x);
}
flush('continue');

// A labeled break out of a nested loop closes both iterators, inner first.
outer: for (const x of traced('o', 3)) {
  for (const y of traced('i', 3)) {
    note('pair ' + x + '/' + y);
    if (y === 20) break outer;
  }
}
flush('labeled');

// A labeled continue of the outer loop closes only the inner iterator.
outer2: for (const x of traced('p', 2)) {
  for (const y of traced('q', 3)) {
    if (y === 10) continue outer2;
  }
}
flush('labeled-continue');

// return from inside the loop closes the iterator before the value leaves.
function firstOver(limit) {
  for (const x of traced('r', 5)) {
    if (x > limit) return 'found ' + x;
  }
  return 'none';
}
note(firstOver(25));
flush('return');

// A throw in the body closes the iterator; the body's error wins even when
// return() throws.
try {
  for (const x of traced('t', 3)) throw new Error('body ' + x);
} catch (e) {
  note('caught ' + e.message);
}
flush('throw');
try {
  for (const x of traced('u', 3, { returnThrows: true })) throw new Error('body ' + x);
} catch (e) {
  note('caught ' + e.message);
}
flush('throw-over-return-throw');

// On break, an error from return() propagates.
try {
  for (const x of traced('v', 3, { returnThrows: true })) break;
} catch (e) {
  note('caught ' + e.message);
}
flush('break-return-throws');

// On break, return() giving a non-object is a TypeError.
try {
  for (const x of traced('w', 3, { returnPrimitive: true })) break;
} catch (e) {
  note('caught ' + e.name);
}
flush('break-return-primitive');
// ...but on a throw the body's error still wins.
try {
  for (const x of traced('w2', 3, { returnPrimitive: true })) throw new RangeError('body');
} catch (e) {
  note('caught ' + e.name);
}
flush('throw-return-primitive');

// No return method: break just leaves.
for (const x of traced('n', 3, { noReturn: true })) break;
flush('no-return');

// Errors from the protocol itself.
function attempt(label, fn) {
  try {
    fn();
    print(label + ': ok');
  } catch (e) {
    print(label + ': ' + e.name);
  }
}
attempt('not-iterable', () => {
  for (const x of {}) {
  }
});
attempt('iterator-not-object', () => {
  for (const x of { [Symbol.iterator]: () => 1 }) {
  }
});
attempt('next-result-not-object', () => {
  const it = { [Symbol.iterator]: () => ({ next: () => 7 }) };
  for (const x of it) {
  }
});
attempt('next-not-callable', () => {
  const it = { [Symbol.iterator]: () => ({ next: 1 }) };
  for (const x of it) {
  }
});
attempt('iterator-method-not-callable', () => {
  for (const x of { [Symbol.iterator]: 3 }) {
  }
});
attempt('null', () => {
  for (const x of null) {
  }
});
// An error thrown by next() does not close the iterator.
{
  let closed = false;
  const it = {
    [Symbol.iterator]() {
      return {
        next() {
          throw new SyntaxError('next');
        },
        return() {
          closed = true;
          return {};
        },
      };
    },
  };
  attempt('next-throws', () => {
    for (const x of it) {
    }
  });
  print('next-throws closed: ' + closed);
}
// Neither does an error thrown by the `done` getter.
{
  let closed = false;
  const it = {
    [Symbol.iterator]() {
      return {
        next() {
          return {
            get done() {
              throw new EvalError('done');
            },
          };
        },
        return() {
          closed = true;
          return {};
        },
      };
    },
  };
  attempt('done-throws', () => {
    for (const x of it) {
    }
  });
  print('done-throws closed: ' + closed);
}

// The loop target is assigned per iteration; a destructuring target that
// throws closes the iterator.
{
  let closed = 0;
  const pairs = {
    [Symbol.iterator]() {
      let i = 0;
      return {
        next() {
          i++;
          return { done: i > 3, value: i === 2 ? null : [i, i * i] };
        },
        return() {
          closed++;
          return {};
        },
      };
    },
  };
  const seen = [];
  attempt('destructure-null', () => {
    for (const [a, b] of pairs) seen.push(a + ':' + b);
  });
  print('destructure-null seen=' + seen.join(',') + ' closed=' + closed);
}

// Assignment targets: for (obj.prop of ...) and for ([a, b] of ...).
{
  const o = {};
  const order = [];
  for (o.last of [1, 2, 3]) order.push(o.last);
  print('member target: ' + order.join(',') + ' last=' + o.last);
  let a, b;
  const acc = [];
  for ([a, b = 'd'] of [[1], [2, 3]]) acc.push(a + b);
  print('pattern target: ' + acc.join(','));
}

// let gives each iteration a fresh binding.
{
  const fns = [];
  for (let x of [1, 2, 3]) fns.push(() => x);
  print('fresh bindings: ' + fns.map((f) => f()).join(','));
}

// Generators as iterables: break runs the generator's finally block.
{
  function* gen() {
    try {
      yield 1;
      yield 2;
      yield 3;
    } finally {
      note('gen finally');
    }
  }
  for (const v of gen()) {
    note('got ' + v);
    if (v === 2) break;
  }
  flush('generator-break');

}
// String iteration goes by code point.
{
  const s = 'a\u{1F600}b\u{10000}c';
  const parts = [];
  for (const ch of s) parts.push(ch.length);
  print('string code points: ' + parts.join(','));
  print('string spread length: ' + [...s].length + ' of ' + s.length);
}

// Array iteration reads length live: elements pushed during the loop are
// visited, holes read as undefined.
{
  const arr = [1, 2];
  const seen = [];
  for (const v of arr) {
    seen.push(v);
    if (arr.length < 5) arr.push(v * 10);
  }
  print('live array: ' + seen.join(','));
  const holes = [, 'x', , ];
  const h = [];
  for (const v of holes) h.push(String(v));
  print('holes: ' + h.join(','));
  const shrink = [1, 2, 3, 4];
  const s2 = [];
  for (const v of shrink) {
    s2.push(v);
    shrink.length = 2;
  }
  print('shrinking array: ' + s2.join(','));
}
