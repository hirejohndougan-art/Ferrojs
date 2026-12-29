// yield* (ECMAScript 15.5.5, YieldExpression : yield * AssignmentExpression):
// how next, throw and return are forwarded to the inner iterator, what the
// expression evaluates to, and the order of protocol calls on a hand-written
// inner iterator.
const log = [];
function flush(label) {
  print(label + ': ' + log.join(' '));
  log.length = 0;
}

// Values sent with next() reach the inner generator; the yield* expression
// evaluates to the inner generator's return value.
function* inner() {
  const a = yield 'i1';
  log.push('inner got ' + a);
  const b = yield 'i2';
  log.push('inner got ' + b);
  return 'inner done';
}
function* outer() {
  const result = yield* inner();
  log.push('outer got ' + result);
  return 'outer done';
}
let g = outer();
const vals = [];
let r;
['ignored', 'A', 'B'].forEach((arg) => {
  r = g.next(arg);
  vals.push(r.value + ':' + r.done);
});
print(vals.join(' '));
flush('forwarded next');

// throw() is forwarded: the inner generator can catch it and continue.
function* catcher() {
  try {
    yield 'c1';
  } catch (e) {
    log.push('inner caught ' + e);
    yield 'c2';
  }
  return 'catcher done';
}
function* wrapsCatcher() {
  const res = yield* catcher();
  yield 'outer saw ' + res;
}
g = wrapsCatcher();
const t = [g.next().value, g.throw('boom').value, g.next().value];
print(t.join(' | '));
flush('forwarded throw');

// An inner throw the inner generator doesn't catch propagates to the outer
// generator's try/catch.
function* noCatch() {
  yield 'n1';
}
function* outerCatches() {
  try {
    yield* noCatch();
  } catch (e) {
    yield 'outer caught ' + e;
  }
}
g = outerCatches();
print([g.next().value, g.throw('up').value, g.next().done].join(' | '));

// return() is forwarded: inner finally blocks run innermost first, and the
// outer generator's finally sees the return too.
function* innerFinally() {
  try {
    yield 'deep';
  } finally {
    log.push('inner finally');
  }
}
function* outerFinally() {
  try {
    yield* innerFinally();
  } finally {
    log.push('outer finally');
  }
}
g = outerFinally();
g.next();
r = g.return('stop');
print('return through yield*: ' + r.value + ' ' + r.done);
flush('forwarded return');

// yield* over iterables that aren't generators: arrays, holes included.
// (Strings are left out: FerroJS has no string iterator yet, see
// tests/diff/pending.txt.)
function* overThings() {
  yield* [1, , 3];
  yield* new Array(2);
}
print([...overThings()].map(String).join(','));

// A hand-written inner iterator: the exact sequence of protocol calls.
function tracedIterator(opts) {
  let i = 0;
  const it = {
    [Symbol.iterator]() {
      log.push('@@iterator');
      return this;
    },
    get next() {
      log.push('get next');
      return function (v) {
        log.push('next(' + v + ')');
        i++;
        return { value: 'v' + i, done: i > 2 };
      };
    },
  };
  if (opts.withThrow) {
    it.throw = function (e) {
      log.push('throw(' + e + ')');
      return { value: 'handled', done: true };
    };
  }
  if (opts.withReturn) {
    it.return = function (v) {
      log.push('return(' + v + ')');
      return { value: 'ret ' + v, done: true };
    };
  }
  return it;
}
function* delegateTo(it) {
  const res = yield* it;
  log.push('result ' + res);
  return res;
}
g = delegateTo(tracedIterator({}));
const out = [];
while (!(r = g.next('s')).done) out.push(r.value);
print(out.join(',') + ' final=' + r.value);
flush('protocol');

// throw() forwarded to an iterator that has a throw method.
g = delegateTo(tracedIterator({ withThrow: true }));
g.next();
r = g.throw('E');
print('inner throw method: ' + r.value + ' ' + r.done);
flush('throw method');

// throw() when the inner iterator has no throw method: the iterator is
// closed with return(), then a TypeError is thrown.
g = delegateTo(tracedIterator({ withReturn: true }));
g.next();
try {
  g.throw('E');
} catch (e) {
  print('missing throw: ' + e.name);
}
flush('no throw method');

// return() forwarded to an iterator with a return method; its result is
// what the outer generator returns.
g = delegateTo(tracedIterator({ withReturn: true }));
g.next();
r = g.return('R');
print('inner return method: ' + r.value + ' ' + r.done);
flush('return method');

// return() when the inner iterator has no return method: the outer
// generator just returns.
g = delegateTo(tracedIterator({}));
g.next();
r = g.return('R2');
print('no return method: ' + r.value + ' ' + r.done);
flush('no return method');

// An inner next() that returns a non-object is a TypeError.
function* badInner() {
  yield* {
    [Symbol.iterator]() {
      return { next: () => 5 };
    },
  };
}
try {
  badInner().next();
} catch (e) {
  print('non-object result: ' + e.name);
}

// yield* of a non-iterable is a TypeError when the yield* runs.
function* notIterable() {
  log.push('before');
  yield* 42;
}
g = notIterable();
try {
  g.next();
} catch (e) {
  log.push(e.name);
}
flush('not iterable');

// Recursive delegation: an in-order walk of a small tree.
function* walk(node) {
  if (!node) return;
  yield* walk(node.left);
  yield node.value;
  yield* walk(node.right);
}
const tree = {
  value: 4,
  left: { value: 2, left: { value: 1 }, right: { value: 3 } },
  right: { value: 6, left: { value: 5 }, right: { value: 7 } },
};
print([...walk(tree)].join(''));
