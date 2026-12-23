// Object constructor, functions and Object.prototype methods (task 1.13a).
// No array literals: they come with 1.12b.
function show(a) {
  var out = '';
  for (var i = 0; i < a.length; i++) {
    out = out + (i ? ',' : '') + String(a[i]);
  }
  return '<' + out + '>';
}
function desc(o, k) {
  var d = Object.getOwnPropertyDescriptor(o, k);
  if (d === undefined) return 'none';
  var s = '';
  var ks = Object.keys(d);
  for (var i = 0; i < ks.length; i++) {
    var v = d[ks[i]];
    s = s + ks[i] + '=' + (typeof v === 'function' ? 'fn' : String(v)) + ';';
  }
  return s;
}

// Key order: indices ascending, then strings in creation order.
var o = { b: 1, 2: 'two', a: 2, 1: 'one' };
o.c = 3;
o[0] = 'zero';
print(show(Object.keys(o)));
print(show(Object.values(o)));
var es = Object.entries(o);
print(es.length + ' ' + show(es[0]) + ' ' + show(es[es.length - 1]));
print(show(Object.getOwnPropertyNames(o)));

// Non-enumerable properties are skipped by keys but not names.
Object.defineProperty(o, 'hidden', { value: 42 });
print(show(Object.keys(o)) + ' ' + show(Object.getOwnPropertyNames(o)));
print(desc(o, 'hidden'));
print(desc(o, 'a'));
print(desc(o, 0));
print(desc(o, 'missing'));

// Accessors.
var acc = { base: 5 };
Object.defineProperty(acc, 'twice', {
  get: function () { return this.base * 2; },
  set: function (v) { this.base = v / 2; },
  enumerable: true,
  configurable: true
});
print(acc.twice);
acc.twice = 30;
print(acc.base + ' ' + acc.twice);
print(desc(acc, 'twice'));
print(show(Object.values(acc)));

// Redefinition rules.
var fixed = {};
Object.defineProperty(fixed, 'x', { value: 1, writable: false, configurable: false });
try { Object.defineProperty(fixed, 'x', { value: 2 }); print('no throw'); }
catch (e) { print(e.name); }
Object.defineProperty(fixed, 'x', { value: 1 });
print(fixed.x);
try { Object.defineProperty(fixed, 'x', { get: function () { return 0; } }); }
catch (e) { print('to accessor: ' + e.name); }
try { Object.defineProperty(fixed, 'y', { get: 1 }); }
catch (e) { print('bad getter: ' + e.name); }
try { Object.defineProperty(fixed, 'z', { value: 1, get: function () {} }); }
catch (e) { print('both: ' + e.name); }
try { Object.defineProperty(fixed, 'w', 5); }
catch (e) { print('not an object: ' + e.name); }

// Indexed properties with attributes.
var idx = {};
Object.defineProperty(idx, 3, { value: 'c', enumerable: true });
idx[1] = 'a';
print(show(Object.keys(idx)) + ' ' + desc(idx, 3));
idx[3] = 'changed';
print(idx[3]);
print(delete idx[3]);
print(delete idx[1]);
print(show(Object.keys(idx)));

// defineProperties and create.
var made = Object.create({ inherited: true }, {
  p: { value: 1, enumerable: true },
  q: { value: 2 }
});
print(made.inherited + ' ' + made.p + ' ' + made.q + ' ' + show(Object.keys(made)));
var bare = Object.create(null);
print(Object.getPrototypeOf(bare) + ' ' + typeof bare.toString);
try { Object.create(1); } catch (e) { print(e.name); }
Object.defineProperties(made, { r: { value: 3, enumerable: true } });
print(show(Object.keys(made)));

// freeze, seal, preventExtensions.
var fr = Object.freeze({ a: 1, 0: 'x' });
fr.a = 2;
fr[0] = 'y';
fr.b = 3;
print(fr.a + ' ' + fr[0] + ' ' + fr.b);
print(Object.isFrozen(fr) + ' ' + Object.isSealed(fr) + ' ' + Object.isExtensible(fr));
print(desc(fr, 'a') + ' ' + desc(fr, 0));
var se = Object.seal({ a: 1 });
se.a = 2;
print(se.a + ' ' + delete se.a + ' ' + Object.isSealed(se) + ' ' + Object.isFrozen(se));
var pe = Object.preventExtensions({ a: 1 });
pe.b = 1;
print(pe.b + ' ' + Object.isExtensible(pe) + ' ' + Object.isSealed(pe));
print(Object.isFrozen(Object.preventExtensions({})));
print(Object.freeze(5) + ' ' + Object.isFrozen(5) + ' ' + Object.isExtensible(5));
(function () {
  'use strict';
  try { fr.a = 9; } catch (e) { print('strict write: ' + e.name); }
  try { delete fr.a; } catch (e) { print('strict delete: ' + e.name); }
})();
var frozenArr = Object.freeze(Object.keys({ a: 1, b: 2 }));
print(Object.isFrozen(frozenArr) + ' ' + frozenArr.length + ' ' + desc(frozenArr, 'length'));

// Prototypes.
var proto = { hello: function () { return 'hi ' + this.name; } };
var child = { name: 'c' };
print(Object.setPrototypeOf(child, proto) === child);
print(child.hello() + ' ' + (Object.getPrototypeOf(child) === proto));
print(proto.isPrototypeOf(child) + ' ' + Object.prototype.isPrototypeOf(child) +
  ' ' + child.isPrototypeOf(proto));
try { Object.setPrototypeOf(proto, child); } catch (e) { print('cycle: ' + e.name); }
try { Object.setPrototypeOf(Object.preventExtensions({}), proto); }
catch (e) { print('non-extensible: ' + e.name); }
print(Object.setPrototypeOf(1, null));
try { Object.setPrototypeOf(undefined, null); } catch (e) { print(e.name); }
try { Object.setPrototypeOf({}, 1); } catch (e) { print(e.name); }

// assign.
var log = '';
var src = {};
Object.defineProperty(src, 'a', { get: function () { log = log + 'a'; return 1; }, enumerable: true });
Object.defineProperty(src, 'b', { value: 2, enumerable: false });
src.c = 3;
var target = {};
Object.defineProperty(target, 'c', { set: function (v) { log = log + 'set' + v; } });
var r = Object.assign(target, src, null, undefined, 7, 'xy');
print((r === target) + ' ' + log + ' ' + target.a + ' ' + target.b + ' ' + target[0] + target[1]);
try { Object.assign(Object.freeze({ a: 1 }), { a: 2 }); } catch (e) { print('frozen target: ' + e.name); }
try { Object.assign(null); } catch (e) { print(e.name); }

// is, hasOwn, hasOwnProperty, propertyIsEnumerable.
print(Object.is(NaN, NaN) + ' ' + Object.is(0, -0) + ' ' + Object.is('a', 'a') + ' ' +
  Object.is({}, {}));
print(Object.hasOwn(o, 'a') + ' ' + Object.hasOwn(child, 'hello') + ' ' + o.hasOwnProperty(1) +
  ' ' + o.hasOwnProperty('hidden'));
print(o.propertyIsEnumerable('a') + ' ' + o.propertyIsEnumerable('hidden') + ' ' +
  o.propertyIsEnumerable('nope'));

// toString, toLocaleString, valueOf and conversions.
print(Object.prototype.toString());
print(String({}) + ' ' + String(function () {} === 1));
var custom = { toString: function () { return 'T'; }, valueOf: function () { return 'V'; } };
print(String(custom) + ' ' + custom.toLocaleString());
var onlyValueOf = { toString: undefined, valueOf: function () { return 'v'; } };
print(String(onlyValueOf));
try { String({ toString: undefined, valueOf: undefined }); } catch (e) { print(e.name); }
try { String({ toString: function () { return {}; }, valueOf: function () { return {}; } }); }
catch (e) { print(e.name); }
var vo = {};
print((vo.valueOf() === vo) + ' ' + (Object(vo) === vo));
print(typeof Object() + ' ' + typeof new Object() + ' ' + typeof Object(null) +
  ' ' + (Object.getPrototypeOf(new Object(undefined)) === Object.prototype));
print(new Error({ toString: function () { return 'from toString'; } }).message);

// Keys through ToPropertyKey.
var keyed = {};
Object.defineProperty(keyed, { toString: function () { return 'k2'; } }, { value: 2, enumerable: true });
print(show(Object.keys(keyed)) + ' ' + keyed.hasOwnProperty({ toString: function () { return 'k2'; } }));

// The functions themselves.
print(Object.length + ' ' + Object.name + ' ' + Object.keys.length + ' ' +
  Object.defineProperty.length + ' ' + Object.prototype.hasOwnProperty.name);
print((Object.prototype.constructor === Object) + ' ' + desc(Object, 'prototype'));
print(desc(Object.prototype, 'toString'));
print(show(Object.keys(Object)) + ' ' + show(Object.keys(Object.prototype)));
try { new Object.keys({}); } catch (e) { print(e.name); }

// getOwnPropertyDescriptors.
var ds = Object.getOwnPropertyDescriptors(acc);
print(show(Object.keys(ds)) + ' ' + desc(ds.base, 'value'));
