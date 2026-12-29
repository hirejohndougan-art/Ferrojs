// String, Boolean and Symbol wrapper objects (ECMA-262 20.4, 20.3, 22.1).
var s = new String('ab');
print(typeof s + ' ' + typeof String('ab') + ' ' + typeof Object('ab'));
print(s.length + ' ' + s[0] + ' ' + s[1] + ' ' + s[2]);
print(s instanceof String);
print('ab' instanceof String);
print(s == 'ab');
print(s === 'ab');
print(s.valueOf() === 'ab');
print(s.toString() === 'ab');
print(new String('ab') == new String('ab'));
print(Object.keys(s).join(','));
print(JSON.stringify(Object.getOwnPropertyNames(s)));
var d = Object.getOwnPropertyDescriptor(s, '0');
print(d.value + ' ' + d.writable + ' ' + d.enumerable + ' ' + d.configurable);
var dl = Object.getOwnPropertyDescriptor(s, 'length');
print(dl.value + ' ' + dl.writable + ' ' + dl.enumerable + ' ' + dl.configurable);
print(0 in s);
print(2 in s);
print('length' in s);
s.extra = 1;
s[5] = 'x';
print(Object.keys(s).join(','));
// Index properties of a String object are read-only.
s[0] = 'z';
print(s[0]);
(function () {
  'use strict';
  try { s[0] = 'z'; print('no throw'); } catch (e) { print('strict write: ' + e.name); }
  try { s.length = 9; print('no throw'); } catch (e) { print('strict length: ' + e.name); }
})();
print(delete s[0]);
print(delete s[5]);
print(Object.keys(s).join(','));
print(Object.keys(new String('xyz')).join(','));

// Methods called on primitives see a fresh wrapper each time.
var prim = 'hi';
prim.foo = 1;
print(prim.foo);
String.prototype.self = function () { return typeof this; };
String.prototype.selfStrict = function () { 'use strict'; return typeof this; };
print('x'.self() + ' ' + 'x'.selfStrict());
delete String.prototype.self;
delete String.prototype.selfStrict;

// Boolean wrappers.
var f = new Boolean(false);
print(typeof f + ' ' + (f ? 'truthy' : 'falsy') + ' ' + f.valueOf() + ' ' + f.toString());
print(f == false);
print(f === false);
print(Boolean(f));
print(new Boolean() + '');
print(new Boolean('') + ' ' + new Boolean('0') + ' ' + new Boolean({}));
print(Boolean.prototype.valueOf.call(true));
try { Boolean.prototype.valueOf.call({}); } catch (e) { print('Boolean valueOf: ' + e.name); }
try { Boolean.prototype.toString.call('true'); } catch (e) { print('Boolean toString: ' + e.name); }
print(Object.prototype.toString.call(f));
print(Object.prototype.toString.call(true));

// Symbol wrappers.
var sym = Symbol('w');
var ws = Object(sym);
print(typeof ws + ' ' + (ws.valueOf() === sym) + ' ' + (ws == sym) + ' ' + (ws === sym));
print(ws.description + ' ' + ws.toString());
print(Object.prototype.toString.call(ws));
try { new Symbol(); } catch (e) { print('new Symbol: ' + e.name); }
try { ws + ''; } catch (e) { print('wrapper + "": ' + e.name); }
var holder = {};
holder[ws] = 'via wrapper';
print(holder[sym]);

// String and Number called as functions vs constructors.
print(String(123) + ' ' + typeof new String(123) + ' ' + new String(123).length);
print(String(null) + ' ' + String(undefined) + ' ' + String());
print(new String().length + ' ' + JSON.stringify(new String()));
print(Object.prototype.toString.call(new String('q')));
print(Object.prototype.toString.call('q'));
print(Object('q') instanceof String);
print(Object(1) instanceof Number);
print(Object(true) instanceof Boolean);
var same = {};
print(Object(same) === same);
print(String.prototype.valueOf.call('v'));
try { String.prototype.valueOf.call({}); } catch (e) { print('String valueOf: ' + e.name); }
try { String.prototype.toString.call(1); } catch (e) { print('String toString: ' + e.name); }
