// Object.defineProperty: defaults, validation of redefinition, and the
// shape of descriptors read back (ValidateAndApplyPropertyDescriptor).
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
function tryIt(f) {
  try {
    return 'ok:' + String(f());
  } catch (e) {
    return e.name;
  }
}

const o = {};
Object.defineProperty(o, 'a', { value: 1 });
print(show(Object.getOwnPropertyDescriptor(o, 'a')));
Object.defineProperty(o, 'b', { get() { return 2; } });
print(show(Object.getOwnPropertyDescriptor(o, 'b')));
Object.defineProperty(o, 'c', { value: 3, writable: true, enumerable: true, configurable: true });
print(show(Object.getOwnPropertyDescriptor(o, 'c')));
print(Object.keys(o).join());
print(JSON.stringify(o));

// Redefining a non-configurable property.
print(tryIt(() => Object.defineProperty(o, 'a', { value: 1 }) === o));
print(tryIt(() => Object.defineProperty(o, 'a', { value: 2 })));
print(tryIt(() => Object.defineProperty(o, 'a', { enumerable: true })));
print(tryIt(() => Object.defineProperty(o, 'a', { configurable: true })));
print(tryIt(() => Object.defineProperty(o, 'a', { get() {} })));
print(tryIt(() => Object.defineProperty(o, 'a', { writable: false }) === o));
print(tryIt(() => Object.defineProperty(o, 'a', { value: -0 })));
print(tryIt(() => Object.defineProperty(o, 'b', { get() { return 9; } })));
print(o.a + ' ' + o.b);

// NaN is SameValue to NaN, so redefining with NaN is allowed.
Object.defineProperty(o, 'n', { value: NaN });
print(tryIt(() => Object.defineProperty(o, 'n', { value: NaN }) === o));

// A writable non-configurable data property can become non-writable,
// but not back.
const w = {};
Object.defineProperty(w, 'x', { value: 1, writable: true });
Object.defineProperty(w, 'x', { value: 5 });
print(show(Object.getOwnPropertyDescriptor(w, 'x')));
Object.defineProperty(w, 'x', { writable: false });
print(tryIt(() => Object.defineProperty(w, 'x', { writable: true })));
print(show(Object.getOwnPropertyDescriptor(w, 'x')));

// Converting between data and accessor on a configurable property keeps
// enumerable and configurable.
const conv = { p: 1 };
Object.defineProperty(conv, 'p', { get() { return 'g'; } });
print(show(Object.getOwnPropertyDescriptor(conv, 'p')));
Object.defineProperty(conv, 'p', { value: 'v' });
print(show(Object.getOwnPropertyDescriptor(conv, 'p')));

// Invalid descriptors.
print(tryIt(() => Object.defineProperty({}, 'x', { value: 1, get() {} })));
print(tryIt(() => Object.defineProperty({}, 'x', { writable: true, set() {} })));
print(tryIt(() => Object.defineProperty({}, 'x', { get: 1 })));
print(tryIt(() => Object.defineProperty({}, 'x', 1)));
print(tryIt(() => Object.defineProperty(1, 'x', {})));
print(tryIt(() => Object.defineProperty({}, 'x', { get: undefined }) !== null));

// Descriptor fields are read from the prototype chain too, in order.
const log = [];
const descProto = { get enumerable() { log.push('enumerable'); return true; } };
const desc = Object.create(descProto);
Object.defineProperty(desc, 'value', { get() { log.push('value'); return 7; } });
const target = {};
Object.defineProperty(target, 'z', desc);
print(log.join() + ' ' + show(Object.getOwnPropertyDescriptor(target, 'z')));

// Keys are converted with ToPropertyKey.
const keyed = {};
Object.defineProperty(keyed, { toString() { return 'k'; } }, { value: 1, enumerable: true });
Object.defineProperty(keyed, 2, { value: 2, enumerable: true });
print(Object.keys(keyed).join());

// defineProperties reads all descriptors before defining any.
const many = Object.defineProperties({}, {
  one: { value: 1, enumerable: true },
  two: { get() { return 2; }, enumerable: true },
  hidden: { value: 3 },
});
print([many.one, many.two, many.hidden, Object.keys(many).join()].join(' '));
const partial = {};
print(tryIt(() => Object.defineProperties(partial, { ok: { value: 1 }, bad: { get: 5 } })));
print('ok' in partial);
