// Destructuring errors (RequireObjectCoercible, GetIterator) and object
// rest (CopyDataProperties, ECMAScript 7.3.25).
function show(...a) {
  let s = '';
  for (let i = 0; i < a.length; i++) s += (i ? ' ' : '') + String(a[i]);
  print(s);
}
function kind(f) {
  try {
    f();
    return 'ok';
  } catch (e) {
    return e instanceof TypeError ? 'TypeError' : 'other ' + e;
  }
}

// Object patterns need an object-coercible value, even when empty.
show(
  kind(() => {
    const {} = null;
  }),
  kind(() => {
    const {} = undefined;
  }),
  kind(() => {
    const { a } = null;
  }),
  kind(() => {
    let x;
    ({ x } = undefined);
  }),
  kind(() => {
    const {} = 0;
  }),
  kind(() => {
    const {} = '';
  }),
);

// Primitives are read through their wrappers.
{
  const { length, constructor } = 'abc';
  const { toFixed } = 1;
  const { description } = Symbol('d');
  show(length, constructor === String, typeof toFixed, description);
}

// Array patterns need an iterable.
show(
  kind(() => {
    const [] = {};
  }),
  kind(() => {
    const [a] = 1;
  }),
  kind(() => {
    const [a] = null;
  }),
  kind(() => {
    const [a] = { [Symbol.iterator]: 1 };
  }),
  kind(() => {
    const [a] = { [Symbol.iterator]: () => 1 };
  }),
  kind(() => {
    const [a] = { [Symbol.iterator]: () => ({}) }.x;
  }),
);

// A nested pattern's value is checked when it is reached.
{
  let reached = false;
  const r = kind(() => {
    const {
      a: { b },
      c = (reached = true),
    } = { a: null };
  });
  show('nested null', r, reached);
}

// Object rest: own enumerable properties, string and symbol keys, minus
// the keys already taken, read through getters.
{
  const sym = Symbol('s');
  const hidden = Symbol('h');
  const proto = { inherited: 1 };
  const src = Object.create(proto);
  src.a = 1;
  src.b = 2;
  src[sym] = 3;
  Object.defineProperty(src, 'ne', { value: 4, enumerable: false });
  Object.defineProperty(src, hidden, { value: 5, enumerable: false });
  let reads = 0;
  Object.defineProperty(src, 'g', {
    get() {
      reads++;
      return 'got';
    },
    enumerable: true,
  });
  const { a, ...rest } = src;
  show(
    a,
    Object.keys(rest).join(','),
    rest[sym],
    hidden in rest,
    'ne' in rest,
    'inherited' in rest,
    rest.g,
    reads,
  );
  show(Object.getPrototypeOf(rest) === Object.prototype);
  const d = Object.getOwnPropertyDescriptor(rest, 'g');
  show(d.writable, d.enumerable, d.configurable, 'get' in d);
}

// Excluded keys go through ToPropertyKey: 1 and '1' are the same key.
{
  const { 1: one, ...rest } = { 1: 'a', 2: 'b', x: 'c' };
  show(one, Object.keys(rest).join(','));
  const k = 'x';
  const { [k]: x, ...rest2 } = { x: 1, y: 2 };
  show(x, Object.keys(rest2).join(','));
}

// Rest of a primitive: a string gives its indices, null throws.
{
  const { ...chars } = 'hi';
  show(Object.keys(chars).join(','), chars[0], chars[1], 'length' in chars);
  const { ...fromNum } = 5;
  show(Object.keys(fromNum).length);
  show(
    kind(() => {
      const { ...r } = null;
    }),
  );
}

// Rest of an array: an object, not an array.
{
  const { 0: first, ...others } = [10, 20, 30];
  show(first, Array.isArray(others), Object.keys(others).join(','), 'length' in others);
}

// Rest key order: integer keys first, then strings, then symbols.
{
  const s1 = Symbol('one');
  const src = { b: 1, 2: 2, a: 3, 1: 4, [s1]: 5 };
  const { ...copy } = src;
  show(Object.keys(copy).join(','), Object.getOwnPropertySymbols(copy).length);
}

// Rest in an assignment pattern can target a member expression.
{
  const holder = {};
  let a;
  ({ a, ...holder.rest } = { a: 1, b: 2, c: 3 });
  show(a, Object.keys(holder.rest).join(','));
}

// Array rest makes a fresh array; nested patterns in rest work.
{
  const [first, ...[second, third]] = [1, 2, 3, 4];
  show(first, second, third);
  const [...copy] = [1, , 3].values();
  show(Array.isArray(copy), copy.length, copy[1], 1 in copy);
  const arr = [1, 2];
  const [...same] = arr;
  show(same === arr, same.join(','));
}

// Holes read as undefined and take defaults.
{
  const [a = 'A', , c = 'C', d = 'D'] = [, 'skip', undefined];
  show(a, c, d);
}

// Errors inside the pattern leave earlier bindings assigned.
{
  let x = 0,
    y = 0;
  try {
    ({ x, y = (() => {
      throw 'stop';
    })() } = { x: 1 });
  } catch (e) {
    show('partial', e, x, y);
  }
}
