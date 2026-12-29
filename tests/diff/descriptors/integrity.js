// preventExtensions, seal, freeze and their tests, in sloppy and strict code.
function tryIt(f) {
  try {
    return 'ok:' + String(f());
  } catch (e) {
    return e.name;
  }
}

const ne = { a: 1 };
print(Object.isExtensible(ne));
print(Object.preventExtensions(ne) === ne);
ne.b = 2;
print([Object.isExtensible(ne), 'b' in ne, Object.isSealed(ne), Object.isFrozen(ne)].join(' '));
delete ne.a;
print([('a' in ne), Object.isSealed(ne), Object.isFrozen(ne)].join(' '));
print(tryIt(() => Object.defineProperty(ne, 'c', { value: 1 })));

const sealed = Object.seal({ x: 1, get g() { return 2; } });
sealed.x = 10;
sealed.y = 1;
delete sealed.x;
print([sealed.x, 'y' in sealed, Object.isSealed(sealed), Object.isFrozen(sealed)].join(' '));
const sd = Object.getOwnPropertyDescriptor(sealed, 'x');
print([sd.writable, sd.enumerable, sd.configurable].join(' '));

const frozen = Object.freeze({ x: 1, nested: { y: 1 }, get g() { return 3; } });
frozen.x = 2;
frozen.nested.y = 2;
print([frozen.x, frozen.nested.y, frozen.g, Object.isFrozen(frozen), Object.isFrozen(frozen.nested)].join(' '));
const fd = Object.getOwnPropertyDescriptor(frozen, 'x');
print([fd.writable, fd.configurable].join(' '));
const gd = Object.getOwnPropertyDescriptor(frozen, 'g');
print([typeof gd.get, 'writable' in gd, gd.configurable].join(' '));

// Empty non-extensible objects are both sealed and frozen.
const empty = Object.preventExtensions({});
print([Object.isSealed(empty), Object.isFrozen(empty)].join(' '));

// Primitives: freeze/seal/preventExtensions return them; the tests say
// frozen, sealed and not extensible.
print([Object.freeze(1), Object.seal('s'), Object.preventExtensions(true)].join(' '));
print([Object.isFrozen(1), Object.isSealed('s'), Object.isExtensible(true)].join(' '));

// Arrays.
const arr = Object.freeze([1, 2, 3]);
arr[0] = 9;
arr.length = 0;
print([arr.join(), arr.length, Object.isFrozen(arr)].join(' '));
print(tryIt(() => arr.push(4)));
print(tryIt(() => arr.pop()));
const sarr = Object.seal([1, 2]);
sarr[0] = 5;
print([sarr.join(), tryIt(() => sarr.push(3)), tryIt(() => sarr.pop())].join(' '));
print(sarr.join());

// Strict code throws where sloppy code silently fails.
(function () {
  'use strict';
  print(tryIt(() => { frozen.x = 5; }));
  print(tryIt(() => { frozen.z = 5; }));
  print(tryIt(() => { delete frozen.x; }));
  print(tryIt(() => { sealed.x = 7; return sealed.x; }));
  print(tryIt(() => { delete sealed.x; }));
  print(tryIt(() => { ne.q = 1; }));
  print(tryIt(() => { arr[5] = 1; }));
  print(tryIt(() => { arr.length = 1; }));
  print(tryIt(() => { frozen.g = 1; }));
  print(tryIt(() => { const o = {}; Object.defineProperty(o, 'r', { value: 1 }); o.r = 2; }));
  print(tryIt(() => { const o = { get only() { return 1; } }; o.only = 2; }));
  print(tryIt(() => { delete Object.prototype; }));
})();

// A non-writable property on the prototype blocks assignment that would
// create an own property.
const proto = Object.defineProperty({}, 'ro', { value: 'proto', writable: false });
const child = Object.create(proto);
child.ro = 'child';
print([child.ro, Object.prototype.hasOwnProperty.call(child, 'ro')].join(' '));
(function () {
  'use strict';
  print(tryIt(() => { child.ro = 'again'; }));
})();
Object.defineProperty(child, 'ro', { value: 'own', writable: true });
print(child.ro);

// A setter on the prototype is called instead.
const setLog = [];
const sp = { set v(x) { setLog.push(x); } };
const sc = Object.create(sp);
sc.v = 1;
print([setLog.join(), Object.prototype.hasOwnProperty.call(sc, 'v')].join(' '));

// setPrototypeOf on a non-extensible object.
print(tryIt(() => Object.setPrototypeOf(Object.preventExtensions({}), {})));
const same = Object.preventExtensions({});
print(tryIt(() => Object.setPrototypeOf(same, Object.prototype) === same));
