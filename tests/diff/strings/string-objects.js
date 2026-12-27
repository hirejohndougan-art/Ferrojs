// String exotic objects and the String constructor: index properties,
// length, enumeration, `in`, definitions over string indices, String() vs
// new String(), and String.raw.
var w = new String('abc');
print([typeof w, typeof String('abc'), w.length, w[0], w[2], w[3], w[-1], w['1'], w['01'], w[1.0], w['1.0']].join(' '));
print([0 in w, 2 in w, 3 in w, '-0' in w, 'length' in w, w.hasOwnProperty(1), w.hasOwnProperty('length'), Object.keys(w).join(','), JSON.stringify(Object.getOwnPropertyNames(w))].join(' '));
var d0 = Object.getOwnPropertyDescriptor(w, 0), dl = Object.getOwnPropertyDescriptor(w, 'length');
print([d0.value, d0.writable, d0.enumerable, d0.configurable, dl.value, dl.writable, dl.enumerable, dl.configurable, Object.getOwnPropertyDescriptor(w, 3)].join(' '));
// Index properties are read-only; extra properties are ordinary.
w[0] = 'z'; w[5] = 'five'; w.extra = 1; w.length = 0;
print([w[0], w[5], w.extra, w.length, String(w), Object.keys(w).join(',')].join(' '));
(function () {
  'use strict';
  var errs = [];
  try { w[1] = 'q'; errs.push('none'); } catch (e) { errs.push(e.name); }
  try { w.length = 1; errs.push('none'); } catch (e) { errs.push(e.name); }
  try { delete w[0]; errs.push('none'); } catch (e) { errs.push(e.name); }
  try { 'abc'[0] = 'z'; errs.push('none'); } catch (e) { errs.push(e.name); }
  try { 'abc'.foo = 1; errs.push('none'); } catch (e) { errs.push(e.name); }
  print('strict writes: ' + errs.join(','));
})();
function define(o, k, d) {
  try { Object.defineProperty(o, k, d); return 'ok'; } catch (e) { return e.name; }
}
print([delete w[0], delete w[9], delete w.extra, define(w, 1, { value: 'b' }), define(w, 1, { value: 'q' }), define(w, 4, { value: 'four', enumerable: true }), w[4]].join(' '));
var keyOrder = new String('xy');
keyOrder.b = 1; keyOrder[10] = 2; keyOrder[3] = 3; keyOrder.a = 4;
print(Object.getOwnPropertyNames(keyOrder).join(','));
// Primitive strings: indexing and length without a wrapper, read-only.
var p = 'hey';
p[0] = 'X'; p.length = 1; p.custom = 5;
print([p, p[0], p.length, p.custom, p['2'], p[3], 'length' in Object(p), Object(p) instanceof String].join(' '));
// String(value) vs new String(value) on symbols and other values.
print([String(Symbol('d')), String(), String(undefined), String(null), String(-0), String([1, [2, 3]]), String({}), new String().length].join(' '));
try { new String(Symbol('e')); } catch (e) { print('new String(symbol): ' + e.name); }
try { '' + Symbol('f'); } catch (e) { print('concat symbol: ' + e.name); }
try { `${Symbol('g')}`; } catch (e) { print('template symbol: ' + e.name); }
print([String.length, String.name, Object.getPrototypeOf(new String('')) === String.prototype, String.prototype.length, typeof String.prototype.valueOf()].join(' '));
// Subclassing String.
class Loud extends String { shout() { return this.toUpperCase() + '!'; } }
var l = new Loud('hey');
print([l.shout(), l.length, l[1], l instanceof Loud, l instanceof String, typeof l, String(l), l + 1].join(' '));
// Wrappers compare as objects; == converts them.
var a1 = new String('a'), a2 = new String('a');
print([a1 == a2, a1 === a2, a1 == 'a', a1 === 'a', a1 < 'b', a1.valueOf() === a2.valueOf()].join(' '));
