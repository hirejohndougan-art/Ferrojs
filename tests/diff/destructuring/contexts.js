// Destructuring in the places a pattern can appear: declarations,
// parameters, catch clauses, arrow functions and methods (loop heads:
// loops.js).
function show(...a) {
  let s = '';
  for (let i = 0; i < a.length; i++) s += (i ? ' ' : '') + String(a[i]);
  print(s);
}

// Parameters: patterns, defaults, and the function's length.
{
  const f1 = function f1({ a, b } = {}, [c, d] = [3, 4]) {
    return [a, b, c, d].join(',');
  };
  const f2 = function ([x] = [1], y) {};
  const f3 = function (p, { q } = {}, r) {};
  const f4 = function f4(...[a, b]) {
    return a + b;
  };
  show(f1(), f1({ a: 1, b: 2 }, [5]), f1.length, f2.length, f3.length, f4(1, 2), f4.length);
}

// A parameter pattern's default can use earlier parameters.
{
  const f = function f(n, { m = n * 2 } = {}, [o = m + 1] = []) {
    return [n, m, o].join(',');
  };
  show(f(1), f(1, { m: 5 }), f(1, undefined, [0]));
}

// A parameter pattern that throws before the body runs.
{
  const needsObj = function needsObj({ a }) {
    return a;
  };
  try {
    needsObj();
  } catch (e) {
    show('param', e instanceof TypeError);
  }
}

// Arrow functions with pattern parameters.
{
  const sum = ([a, b]) => a + b;
  const pick = ({ x, y: { z } }) => x + z;
  const def = ({ v = 7 } = {}) => v;
  show(sum([2, 3]), pick({ x: 1, y: { z: 2 } }), def(), def({ v: 1 }), sum.length);
}

// Methods and setters with pattern parameters.
{
  const o = {
    m({ a }, [b]) {
      return a + b;
    },
    set s([x, y]) {
      this.got = x + y;
    },
  };
  o.s = [1, 2];
  show(o.m({ a: 'a' }, ['b']), o.got);
}

// Catch parameters.
{
  try {
    throw { code: 42, info: { where: 'here' } };
  } catch ({ code, info: { where }, missing = 'm' }) {
    show(code, where, missing);
  }
  try {
    throw ['x', 'y'];
  } catch ([x, y]) {
    show(x, y);
  }
  try {
    try {
      throw null;
    } catch ({ a }) {
      show('unreachable');
    }
  } catch (e) {
    show('catch null', e instanceof TypeError);
  }
}

// var patterns hoist; let/const patterns have a TDZ.
{
  show(typeof hoisted);
  var [hoisted] = ['h'];
  show(hoisted);
  try {
    const [later = early] = [];
    const early = 1;
  } catch (e) {
    show('tdz', e instanceof ReferenceError);
  }
}

// Self-reference in a let pattern's default is a TDZ error.
{
  try {
    let { a = a } = {};
  } catch (e) {
    show('self', e instanceof ReferenceError);
  }
}

// Swap and rotate with array assignment.
{
  let a = 1,
    b = 2,
    c = 3;
  [a, b] = [b, a];
  [a, b, c] = [b, c, a];
  show(a, b, c);
}

// Assignment targets can be any reference: members, computed members,
// nested patterns, and they may repeat.
{
  const o = { arr: [] };
  let i = 0;
  [o.arr[i++], o.arr[i++], o['k' + i]] = ['p', 'q', 'r'];
  show(o.arr.join(''), o.k2, i);
  let x;
  ({ a: x, b: x } = { a: 1, b: 2 });
  show(x);
  let deep;
  ({ p: [{ q: deep }] } = { p: [{ q: 'deep' }] });
  show(deep);
}

// Default values name anonymous functions and classes after the binding.
{
  const { fn = function () {}, arrow = () => {}, cls = class {} } = {};
  const [afn = function () {}] = [];
  let assigned;
  ({ q: assigned = () => {} } = {});
  show(fn.name, arrow.name, cls.name, afn.name, assigned.name);
  const { named = function inner() {} } = {};
  show(named.name);
}

// Shorthand with defaults, and keys that are not identifiers.
{
  const { 'a-b': ab, 0: zero, [1 + 1]: two, if: kw } = { 'a-b': 'AB', 0: 'Z', 2: 'T', if: 'IF' };
  show(ab, zero, two, kw);
}

// Generators and destructured yields.
{
  const g = function* g() {
    const [a, b] = yield 'first';
    const { c } = yield a + b;
    return c;
  };
  const it = g();
  const r1 = it.next();
  const r2 = it.next([1, 2]);
  const r3 = it.next({ c: 'C' });
  show(r1.value, r2.value, r3.value, r3.done);
}
