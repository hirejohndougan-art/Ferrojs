// Reading properties back: getOwnPropertyNames order, descriptors of
// built-ins, propertyIsEnumerable, and descriptor objects.
function show(d) {
  if (d === undefined) return 'undefined';
  const parts = [];
  const keys = ['value', 'writable', 'get', 'set', 'enumerable', 'configurable'];
  for (let i = 0; i < keys.length; i++) {
    const k = keys[i];
    if (k in d) {
      const v = d[k];
      parts.push(k + '=' + (typeof v === 'function' ? 'fn' : String(v)));
    }
  }
  return parts.join(',');
}

const o = { b: 1, 10: 'ten', a: 2, 1: 'one', [Symbol('s')]: 3 };
Object.defineProperty(o, 'hidden', { value: 4 });
o['-1'] = 'neg';
o['01'] = 'lead';
o[4294967294] = 'max';
o[4294967295] = 'notindex';
print(Object.getOwnPropertyNames(o).join());
print(Object.keys(o).join());
print(Object.getOwnPropertySymbols(o).length);

const arr = ['x', 'y'];
arr.extra = true;
print(Object.getOwnPropertyNames(arr).join());
print(show(Object.getOwnPropertyDescriptor(arr, 'length')));
print(show(Object.getOwnPropertyDescriptor(arr, 0)));
print(Object.getOwnPropertyDescriptor(arr, 5) === undefined);

function f(a, b) {}
print(show(Object.getOwnPropertyDescriptor(f, 'length')));
print(show(Object.getOwnPropertyDescriptor(f, 'name')));
print(show(Object.getOwnPropertyDescriptor(f, 'prototype')));
print(show(Object.getOwnPropertyDescriptor(f.prototype, 'constructor')));
print(show(Object.getOwnPropertyDescriptor(Math, 'PI')));
print(show(Object.getOwnPropertyDescriptor(Object.prototype, 'toString')));
print(show(Object.getOwnPropertyDescriptor(globalThis, 'undefined')));
print(show(Object.getOwnPropertyDescriptor(globalThis, 'Object')));

class C {
  m() {}
  get g() { return 1; }
  static s() {}
}
print(show(Object.getOwnPropertyDescriptor(C.prototype, 'm')));
print(show(Object.getOwnPropertyDescriptor(C.prototype, 'g')));
print(show(Object.getOwnPropertyDescriptor(C, 's')));
print(show(Object.getOwnPropertyDescriptor(C, 'prototype')));

// Primitive receivers.
print(show(Object.getOwnPropertyDescriptor('abc', 1)));
print(show(Object.getOwnPropertyDescriptor('abc', 'length')));
print(Object.getOwnPropertyNames('ab').join());

// propertyIsEnumerable only looks at own properties.
const child = Object.create({ inherited: 1 });
child.own = 1;
Object.defineProperty(child, 'quiet', { value: 1 });
print([
  child.propertyIsEnumerable('own'),
  child.propertyIsEnumerable('quiet'),
  child.propertyIsEnumerable('inherited'),
  [1].propertyIsEnumerable(0),
  [1].propertyIsEnumerable('length'),
].join(' '));

// getOwnPropertyDescriptors includes symbols and non-enumerables.
const sym = Symbol('k');
const src = { a: 1, [sym]: 2 };
Object.defineProperty(src, 'h', { value: 3 });
const all = Object.getOwnPropertyDescriptors(src);
print([Object.keys(all).join(), Object.getOwnPropertySymbols(all).length, show(all.h)].join(' '));

// Copying with descriptors keeps accessors; Object.assign calls them.
let calls = 0;
const withGetter = { get v() { calls++; return calls; } };
const copy = Object.defineProperties({}, Object.getOwnPropertyDescriptors(withGetter));
const spread = Object.assign({}, withGetter);
print([calls, typeof Object.getOwnPropertyDescriptor(copy, 'v').get, show(Object.getOwnPropertyDescriptor(spread, 'v'))].join(' '));

// A descriptor is a fresh ordinary object each time.
const d1 = Object.getOwnPropertyDescriptor(src, 'a');
const d2 = Object.getOwnPropertyDescriptor(src, 'a');
print([d1 === d2, Object.getPrototypeOf(d1) === Object.prototype, Object.keys(d1).join()].join(' '));
const ad = Object.getOwnPropertyDescriptor(withGetter, 'v');
print(Object.keys(ad).join());
