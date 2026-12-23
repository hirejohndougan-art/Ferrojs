// Primitive wrappers, conversions, Boolean and Number (task 1.13d).
// No array literals: they come with 1.12b.
var b = new Boolean(false);
print(typeof b + ' ' + b.valueOf() + ' ' + String(b) + ' ' + (b ? 'truthy' : 'falsy') + ' ' + Boolean(b));
print(Boolean('') + ' ' + Boolean('x') + ' ' + Boolean(0) + ' ' + Boolean(NaN) + ' ' + Boolean({}) + ' ' + Boolean(Symbol()));
print(true.toString() + ' ' + false.valueOf() + ' ' + Object.prototype.toString.length);
var n = new Number(42);
print(typeof n + ' ' + (n + 1) + ' ' + (n * 2) + ' ' + String(n) + ' ' + (n == 42) + ' ' + (n === 42));
print(Number('  12  ') + ' ' + Number('0x1f') + ' ' + Number('') + ' ' + Number('1e3') + ' ' + Number(null) + ' ' + Number(undefined) + ' ' + Number(true) + ' ' + Number('abc'));
print(Number() + ' ' + Number({ valueOf: function () { return 7; } }) + ' ' + Number({ toString: function () { return '8'; } }));
print(Number.MAX_SAFE_INTEGER + ' ' + Number.MIN_SAFE_INTEGER + ' ' + Number.EPSILON + ' ' + Number.MAX_VALUE + ' ' + Number.MIN_VALUE);
print(Number.isInteger(5) + ' ' + Number.isInteger(5.5) + ' ' + Number.isSafeInteger(2 ** 53) + ' ' + Number.isNaN('x') + ' ' + isNaN('x') + ' ' + Number.isFinite('1') + ' ' + isFinite('1'));
print(parseInt('42px') + ' ' + parseInt('0x1f') + ' ' + parseInt('z', 36) + ' ' + parseInt('  -08') + ' ' + parseInt('') + ' ' + parseInt('11', 2) + ' ' + (Number.parseInt === parseInt));
print(parseFloat('3.14abc') + ' ' + parseFloat('.5') + ' ' + parseFloat('-Infinity') + ' ' + parseFloat('1e-3x') + ' ' + parseFloat('x'));
print((255).toString(16) + ' ' + (255).toString(2) + ' ' + (0.5).toString(2) + ' ' + (-255).toString(36) + ' ' + (3.75).toString(8));
print((1.005).toFixed(2) + ' ' + (2.5).toFixed(0) + ' ' + (123.456).toFixed(1) + ' ' + (0).toFixed(2) + ' ' + (1e21).toFixed(2) + ' ' + (-1.5).toFixed(0));
print((123456).toExponential(2) + ' ' + (0.00015).toExponential() + ' ' + (5).toExponential(0) + ' ' + NaN.toExponential(2));
print((123.456).toPrecision(4) + ' ' + (0.000123).toPrecision(2) + ' ' + (123456).toPrecision(2) + ' ' + (1).toPrecision() + ' ' + Infinity.toPrecision(3));
try { (1).toFixed(101); } catch (e) { print('toFixed: ' + e.name); }
try { (1).toString(1); } catch (e) { print('radix: ' + e.name); }
try { Number.prototype.valueOf.length; Number.prototype.toFixed.length; } catch (e) { print('unreached'); }
print(Number.prototype.toFixed.length + ' ' + Number.prototype.toString.length + ' ' + Number.length + ' ' + parseInt.length);

// Wrappers from ToObject.
var w = Object('ab');
print(typeof w + ' ' + w.length + ' ' + w[0] + w[1] + ' ' + Object.keys(w).length + ' ' + w.valueOf() + ' ' + (w + 'c'));
var d = Object.getOwnPropertyDescriptor(w, 0);
print(d.value + ' ' + d.writable + ' ' + d.enumerable + ' ' + d.configurable);
var s = new String('xyz');
print(typeof s + ' ' + s.length + ' ' + String(s) + ' ' + s.toString() + ' ' + Object.getOwnPropertyNames(s).length);
print(Object.prototype.toString.length + ' ' + typeof Object(1) + ' ' + Object(true).valueOf() + ' ' + Object(5).toFixed(1));
print((function () { return typeof this; }).length + ' ' + Object.keys('hi').length + ' ' + Object.getOwnPropertyNames(5).length);
var sym = Symbol('w');
var sw = Object(sym);
print(typeof sw + ' ' + (sw.valueOf() === sym) + ' ' + sw.description + ' ' + sw.toString());

// Operators on objects.
var v = { valueOf: function () { return 10; }, toString: function () { return 'str'; } };
print((v + 1) + ' ' + (v * 2) + ' ' + (v - 1) + ' ' + (v > 5) + ' ' + (v < 5) + ' ' + ('x' + v) + ' ' + `${v}`);
print((v == 10) + ' ' + (v == 'str') + ' ' + (-v) + ' ' + (+v) + ' ' + (~v) + ' ' + (v % 3));
var tp = {};
tp[Symbol.toPrimitive] = function (hint) { return hint === 'number' ? 1 : hint; };
print((+tp) + ' ' + (tp + '') + ' ' + `${tp}` + ' ' + (tp * 3) + ' ' + (tp == 'default'));
var cnt = 0;
var o2 = { valueOf: function () { cnt++; return cnt; } };
o2++;
print(o2 + ' ' + cnt);
var key = { toString: function () { return 'k'; } };
var obj = {};
obj[key] = 1;
print(obj.k + ' ' + (key in obj) + ' ' + delete obj[key] + ' ' + obj.k);
try { ({ valueOf: function () { return {}; }, toString: function () { return {}; } }) + 1; } catch (e) { print('no prim: ' + e.name); }
try { Symbol() * 1; } catch (e) { print('sym num: ' + e.name); }
print((Symbol() == 1) + ' ' + (sym == sym) + ' ' + (sw == sym));
function sloppy() { return this; }
var t1 = sloppy.length;
print(typeof (5).constructor + ' ' + t1);
