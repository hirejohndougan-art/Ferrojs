// JSON.stringify: the order of operations in SerializeJSONProperty,
// replacer functions and lists, gap handling and which keys are visited
// (ECMA-262 25.5.2). Side task side-json-corpus.
const log = [];

// The replacer is called first with the key '' on a wrapper holder, then
// depth-first, with `this` the object that holds the value.
const seen = [];
JSON.stringify({ a: [10, { b: 2 }], c: 3 }, function (k, v) {
  seen.push(JSON.stringify(k) + ':' + (Array.isArray(this) ? 'array' : typeof this) + ':' + (k === '' ? Object.keys(this).join('|') : typeof v));
  return v;
});
print(seen.join(' '));

// toJSON runs before the replacer, and both get the key as a string.
const order = [];
const val = {
  toJSON(k) {
    order.push('toJSON(' + JSON.stringify(k) + ')');
    return { inner: 1 };
  },
};
print(JSON.stringify([val, { x: val }], function (k, v) {
  order.push('replacer(' + JSON.stringify(k) + ')');
  return v;
}));
print(order.join(' '));

// toJSON found on the prototype chain; a non-callable toJSON is ignored.
function Point(x, y) {
  this.x = x;
  this.y = y;
}
Point.prototype.toJSON = function () {
  return [this.x, this.y];
};
print(JSON.stringify({ p: new Point(1, 2), q: { toJSON: 5, r: 1 } }));

// Getters run once each, in property order; non-enumerable and symbol
// keys are skipped; integer keys come first.
const withGetters = {
  b: 1,
  get a() {
    log.push('get a');
    return 'A';
  },
  2: 'two',
  [Symbol('s')]: 'sym',
  get z() {
    log.push('get z');
    return undefined;
  },
};
Object.defineProperty(withGetters, 'hidden', { value: 'h', enumerable: false });
print(JSON.stringify(withGetters));
print(log.join(','));

// A replacer list: duplicates dropped, numbers turned into strings,
// Number and String wrappers accepted, other values ignored, and the list
// order (not the object's) decides the output order.
print(JSON.stringify({ 1: 'one', b: 'B', a: 'A', c: 'C', t: true },
  ['b', 1, new String('a'), new Number(1), 'b', {}, true, null, 'missing', 't']));
// The list also filters nested objects but not arrays.
print(JSON.stringify({ a: { a: 1, b: 2 }, b: [{ a: 1, b: 2 }, 3] }, ['a', 'b', 'b']));
// An array replacer that is empty keeps arrays but empties objects.
print(JSON.stringify({ a: 1, b: [1, { c: 2 }] }, []));

// A replacer function can replace values with new objects, which are then
// walked themselves; returning undefined drops object members but puts null
// in arrays.
print(JSON.stringify({ a: 1, b: 2, list: [1, 2, 3] }, function (k, v) {
  if (k === 'a') return { replaced: true };
  if (k === 'b') return undefined;
  if (k === '1') return undefined;
  return v;
}));

// Wrappers returned by a replacer are unwrapped; functions and symbols
// returned from it vanish.
print(JSON.stringify([1, 2, 3, 4], function (k, v) {
  if (k === '0') return new String('s');
  if (k === '1') return new Boolean(true);
  if (k === '2') return function () {};
  if (k === '3') return Symbol('x');
  return v;
}));

// Gap: numbers are clamped to 10 and truncated, strings cut to 10
// characters, wrappers unwrapped, anything else ignored.
const nested = { a: [1, { b: 2 }], c: {} , d: [] };
print(JSON.stringify(nested, null, 3.9));
print(JSON.stringify(nested, null, new Number(1)));
print(JSON.stringify(nested, null, new String('\t')));
print(JSON.stringify(nested, null, 0) + ' ' + JSON.stringify(nested, null, -4) + ' ' + JSON.stringify(nested, null, ''));
print(JSON.stringify(nested, null, true) + ' ' + JSON.stringify(nested, null, {}));
print(JSON.stringify([1], null, 20).split('\n')[1].length + ' ' + JSON.stringify([1], null, '0123456789ABC').split('\n')[1]);

// Holes and array-likes: holes become null, extra non-index properties on
// arrays are not written, length is read.
const holes = [1, , 3];
holes.extra = 'no';
print(JSON.stringify(holes) + ' ' + JSON.stringify(new Array(3)) + ' ' + JSON.stringify({ length: 2, 0: 'a' }));

// Numbers.
print(JSON.stringify([0, -0, 1e21, 1e-7, 123.456, -1.5e300, 2 ** 53, 0.1 + 0.2, NaN, Infinity]));

// Strings: escapes, control characters as \u00XX, and lone surrogates kept
// as escapes (well-formed JSON.stringify).
let controls = '';
for (let i = 0; i < 32; i++) controls += String.fromCharCode(i);
print(JSON.stringify(controls));
const lone = (code) => String.fromCharCode(code);
print(JSON.stringify(lone(0xd800) + ' x ' + lone(0xdfff) + ' \ud83d\ude00 \udbff\udfff ' + lone(0xdc00) + lone(0xd800) + ' \u007f \u00e9'));
print(JSON.stringify({ '\n key "q"': 1 }));

// Cycles throw a TypeError, including through toJSON and the replacer;
// the same object twice side by side is fine.
const a = [];
a.push({ back: a });
try {
  JSON.stringify(a);
} catch (e) {
  print('cycle: ' + e.name);
}
const viaReplacer = { k: 1 };
try {
  JSON.stringify(viaReplacer, function (k, v) {
    return k === 'k' ? viaReplacer : v;
  });
} catch (e) {
  print('replacer cycle: ' + e.name);
}
const viaToJSON = {
  toJSON() {
    return { again: viaToJSON2 };
  },
};
const viaToJSON2 = { self: null };
viaToJSON2.self = viaToJSON2;
try {
  JSON.stringify(viaToJSON);
} catch (e) {
  print('toJSON cycle: ' + e.name);
}

// Errors thrown by getters, toJSON and the replacer propagate unchanged.
class Marker extends Error {}
[
  { get x() { throw new Marker(); } },
  { toJSON() { throw new Marker(); } },
].forEach(function (thrower) {
  try {
    JSON.stringify(thrower);
  } catch (e) {
    print('propagated: ' + (e instanceof Marker));
  }
});
try {
  JSON.stringify({ a: 1 }, function () {
    throw new Marker();
  });
} catch (e) {
  print('replacer threw: ' + (e instanceof Marker));
}

// Top-level values.
print([JSON.stringify(null), JSON.stringify(true), JSON.stringify('s'), JSON.stringify(42),
  JSON.stringify(new Boolean(false)), JSON.stringify(Object('x')), String(JSON.stringify(() => 1))].join(' '));
print(JSON.stringify({ toJSON() { return undefined; } }) === undefined);

// Deep nesting stringifies without trouble.
let deep = 0;
for (let i = 0; i < 300; i++) deep = [deep];
print(JSON.stringify(deep).length);

// Mutation during the walk: the key list is taken before the members are
// visited, so a deleted sibling is read as undefined (and dropped), and an
// array's length is read once.
const mut = { a: 1 };
Object.defineProperty(mut, 'b', {
  get() {
    delete this.c;
    return 2;
  },
  enumerable: true,
});
mut.c = 3;
print(JSON.stringify(mut));
const shrink = [1, 2, 3];
print(JSON.stringify(shrink, function (k, v) {
  if (k === '0') shrink.length = 1;
  return v;
}));
print(JSON.stringify({ a: 1, b: 2 }, function (k, v) {
  if (k === 'a') delete this.b;
  return v;
}));
// The replacer's result for the root is what gets serialized.
print(JSON.stringify({ a: 1 }, function (k, v) {
  return k === '' ? [1, 2] : v;
}));
// Only own enumerable properties; inherited ones are skipped.
print(JSON.stringify(Object.create({ inherited: 1 }, { own: { value: 2, enumerable: true } })));
// Array-index keys up to 2**32 - 2 sort first; 2**32 - 1 is an ordinary key.
print(JSON.stringify(JSON.parse('{"4294967295":1,"4294967294":2,"a":3,"1":4}')));
