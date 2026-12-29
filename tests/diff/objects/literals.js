// Object literals: computed keys, shorthand, methods,
// accessors, duplicate keys and key canonicalization. Spread and
// `__proto__` are in literal-spread.js and literal-proto.js.

function keysOf(o) {
  var out = [];
  var ks = Object.getOwnPropertyNames(o);
  for (var i = 0; i < ks.length; i++) out.push(ks[i]);
  return out.join(',');
}

// Computed keys are evaluated in order and converted with ToPropertyKey.
var log = [];
function key(k) { log.push('key ' + k); return k; }
function val(v) { log.push('val ' + v); return v; }
var ordered = { [key('a')]: val(1), [key('b')]: val(2), c: val(3) };
print(log.join(' | '));
print(keysOf(ordered));

var objKey = { toString: function () { log.push('toString'); return 'fromObj'; } };
log = [];
var withObjKey = { [objKey]: 1 };
print(log.join(' | ') + ' ' + keysOf(withObjKey));

var prim = { [Symbol.toPrimitive]: function (hint) { return 'hint-' + hint; } };
print(keysOf({ [prim]: 0 }));

// Numeric keys are canonicalized to strings.
var nums = { 1.5: 'a', 0x10: 'b', 1e3: 'c', [2 ** 53]: 'd', [-0]: 'e', .5: 'f' };
print(keysOf(nums));
print(nums['16'] + nums['1000'] + nums['0'] + nums['0.5']);

// Integer-like keys come first, ascending; then strings in creation order.
var mixed = { z: 1, 10: 1, a: 1, 2: 1, '01': 1, [Symbol('s')]: 1, '-1': 1, 4294967294: 1, 4294967295: 1 };
print(keysOf(mixed));
print(Object.getOwnPropertySymbols(mixed).length);

// Duplicate keys: the last value wins, the first position is kept.
var dup = { a: 1, b: 2, a: 3 };
print(keysOf(dup) + ' ' + dup.a);
var dupComputed = { x: 1, ['x']: 2, y: 3 };
print(keysOf(dupComputed) + ' ' + dupComputed.x);

// A data property followed by an accessor of the same name, and back.
var dataThenGet = { p: 1, get p() { return 'getter'; } };
var d1 = Object.getOwnPropertyDescriptor(dataThenGet, 'p');
print(dataThenGet.p + ' ' + ('value' in d1) + ' ' + typeof d1.set);
var getThenData = { get q() { return 'getter'; }, q: 2 };
var d2 = Object.getOwnPropertyDescriptor(getThenData, 'q');
print(getThenData.q + ' ' + ('get' in d2));

// A getter and setter defined separately join into one property.
var store = 0;
var acc = { get v() { return store; }, other: 1, set v(x) { store = x * 2; } };
acc.v = 21;
var d3 = Object.getOwnPropertyDescriptor(acc, 'v');
print(acc.v + ' ' + typeof d3.get + ' ' + typeof d3.set + ' ' + d3.enumerable + ' ' + d3.configurable);
print(keysOf(acc));

// A getter alone: assignment is ignored in sloppy mode, throws in strict.
var onlyGet = { get g() { return 'g'; } };
onlyGet.g = 'changed';
print(onlyGet.g);
(function () {
  'use strict';
  try { onlyGet.g = 'changed'; print('no throw'); } catch (e) { print('strict: ' + e.name); }
})();

// A setter alone reads as undefined.
var onlySet = { set s(x) { this._s = x; } };
onlySet.s = 4;
print(onlySet.s + ' ' + onlySet._s);

// Literal properties are writable, enumerable and configurable.
var plain = { w: 1, m() {} };
var dw = Object.getOwnPropertyDescriptor(plain, 'w');
var dm = Object.getOwnPropertyDescriptor(plain, 'm');
print(dw.writable + ' ' + dw.enumerable + ' ' + dw.configurable);
print(dm.writable + ' ' + dm.enumerable + ' ' + dm.configurable);

// Methods are not constructors and have no prototype; functions are.
var kinds = {
  m() { return 1; },
  f: function () { return 2; },
  a: () => 3,
  *gen() { yield 4; },
  get acc() { return 5; },
};
print('prototype' in kinds.m);
print('prototype' in kinds.f);
print('prototype' in kinds.a);
print(typeof kinds.gen.prototype);
try { new kinds.m(); print('constructed'); } catch (e) { print('new method: ' + e.name); }
try { new kinds.a(); print('constructed'); } catch (e) { print('new arrow: ' + e.name); }
print(typeof new kinds.f());
print(kinds.gen().next().value);

// Function names come from the key (computed keys: literal-names.js).
var named = {
  plain: function () {},
  arrow: () => {},
  m() {},
  get getter() { return 0; },
  set setter(x) {},
  123: function () {},
  'with space': () => {},
  given: function inner() {},
};
print([named.plain.name, named.arrow.name, named.m.name, named[123].name,
  named['with space'].name, named.given.name].join('|'));
print(Object.getOwnPropertyDescriptor(named, 'getter').get.name + '|' +
  Object.getOwnPropertyDescriptor(named, 'setter').set.name);
print(named.m.length + ' ' + (function (a, b) {}).length + ' ' + ({ x(a, b = 1, c) {} }).x.length);

// Shorthand properties capture the current binding values.
var sa = 1, sb = 'two';
var short = { sa, sb };
sa = 100;
print(short.sa + ' ' + short.sb + ' ' + keysOf(short));

// `this` in methods, arrows and getters inside literals.
var self = {
  name: 'self',
  method() { return this.name; },
  arrowInMethod() { var f = () => this.name; return f(); },
  get viaGetter() { return this.name; },
};
print(self.method() + ' ' + self.arrowInMethod() + ' ' + self.viaGetter);
var extracted = self.method;
print(extracted.call({ name: 'other' }));

// Nested literals and trailing commas.
var nested = { a: { b: { c: [1, 2, { d: 'deep' },], }, }, };
print(nested.a.b.c[2].d + ' ' + nested.a.b.c.length);

// Reserved words and string keys as property names.
var reserved = { if: 1, class: 2, new: 3, typeof: 4, 'a-b': 5, '': 6, default: 7 };
print(reserved.if + reserved.class + reserved.new + reserved.typeof + reserved['a-b'] + reserved[''] + reserved.default);
print(keysOf(reserved));

// Each evaluation makes a new object.
function make() { return { n: 0 }; }
var m1 = make(), m2 = make();
m1.n = 1;
print((m1 === m2) + ' ' + m2.n);
