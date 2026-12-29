// Destructuring evaluation order: property reads, computed keys,
// defaults and assignment targets (ECMAScript 14.3.3, 13.15.5).
const log = [];
function show(...a) {
  let s = '';
  for (let i = 0; i < a.length; i++) s += (i ? ' ' : '') + String(a[i]);
  print(s);
}
function flush(label) {
  show(label + ':', log.join(','));
  log.length = 0;
}
function src() {
  return {
    get a() {
      log.push('get a');
      return undefined;
    },
    get b() {
      log.push('get b');
      return null;
    },
    get c() {
      log.push('get c');
      return 3;
    },
  };
}
function key(k) {
  log.push('key ' + k);
  return k;
}
function dflt(v) {
  log.push('default ' + v);
  return v;
}

// Binding pattern: each key is evaluated, then read, then its default.
{
  const { [key('a')]: a = dflt(1), [key('b')]: b = dflt(2), [key('c')]: c = dflt(4) } = src();
  flush('binding');
  show(a, b, c);
}

// A default runs only for undefined, never for null, 0, '' or false.
{
  const { p = dflt('p'), q = dflt('q'), r = dflt('r'), s = dflt('s'), t = dflt('t') } = {
    p: null,
    q: 0,
    r: '',
    s: false,
  };
  flush('falsy');
  show(p, q, r, s, t);
}

// Assignment pattern: the target reference comes before the read.
{
  const target = {
    set x(v) {
      log.push('set x=' + v);
    },
    set y(v) {
      log.push('set y=' + v);
    },
  };
  const obj = function obj() {
    log.push('target object');
    return target;
  };
  ({ [key('a')]: obj().x = dflt('dx'), [key('c')]: obj()[key('y')] } = src());
  flush('assignment');
}

// Array assignment: target reference, then the iterator step, then the
// default, then the store.
{
  const target = {
    set v(x) {
      log.push('set v=' + x);
    },
  };
  const obj = function obj() {
    log.push('target');
    return target;
  };
  const iterable = {
    [Symbol.iterator]() {
      log.push('iterator');
      let i = 0;
      return {
        next() {
          log.push('next ' + i);
          return { value: i++ === 0 ? undefined : 'two', done: i > 3 };
        },
      };
    },
  };
  [obj().v = dflt('d'), obj().v] = iterable;
  flush('array assignment');
}

// The initializer is evaluated before any part of the pattern.
{
  const init = function init() {
    log.push('init');
    return { m: 1 };
  };
  const { [key('m')]: m } = init();
  flush('initializer first');
  show(m);
}

// Later defaults can see earlier bindings; nested patterns read in order.
{
  const {
    first = dflt(10),
    second = first + 1,
    nested: { [key('inner')]: inner = second * 2 } = (log.push('nested default'), {}),
  } = {};
  flush('dependent defaults');
  show(first, second, inner);
}

// An assignment expression's value is the right-hand side itself.
{
  let a, b;
  const rhs = [1, 2];
  const value = ([a, b] = rhs);
  show(value === rhs, a, b);
  const o = { k: 5 };
  const v2 = ({ k: a } = o);
  show(v2 === o, a);
}

// Computed keys are converted with ToPropertyKey once each.
{
  let conversions = 0;
  const k = {
    toString() {
      conversions++;
      return 'z';
    },
  };
  const { [k]: z } = { z: 'zed' };
  show(z, conversions);
}
