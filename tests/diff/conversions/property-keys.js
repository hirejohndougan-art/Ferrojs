// ToPropertyKey (ECMA-262 7.1.19) and the order of evaluation and conversion
// in property access, assignment and the `in` operator.
var log = [];
function key(name, value) {
  return { toString: function () { log.push('key ' + name); return value; } };
}
function obj(name, target) {
  log.push('obj ' + name);
  return target;
}
function flush(label) {
  print(label + ': ' + log.join(', '));
  log = [];
}

// Numbers, booleans, null and undefined become strings.
var o = {};
o[1] = 'a'; o[1.5] = 'b'; o[-0] = 'c'; o[1e21] = 'd'; o[true] = 'e'; o[null] = 'f'; o[undefined] = 'g';
o[NaN] = 'h'; o[0.000001] = 'i'; o[1e-7] = 'j';
print(Object.keys(o).join('|'));
print(o['1'] + o['1.5'] + o['0'] + o['1e+21'] + o['true'] + o['null'] + o['undefined'] + o['NaN'] + o['0.000001'] + o['1e-7']);

// Symbols stay symbols; symbol-keyed properties are not in Object.keys.
var s = Symbol('k');
o[s] = 'sym';
print(o[s] + ' ' + Object.keys(o).length + ' ' + (s in o));

// Arrays: canonical numeric strings are indices, others are not.
var arr = [];
arr['2'] = 'x';
arr['02'] = 'y';
arr['2.0'] = 'z';
arr[-1] = 'neg';
arr[4294967295] = 'max';
print(arr.length + ' ' + Object.keys(arr).join('|'));
var arr2 = [];
arr2[4294967294] = 'last';
print(arr2.length);

// Key conversion happens once, after the object and key are evaluated.
var target = {};
obj('t', target)[key('k1', 'p')] = (log.push('rhs'), 1);
flush('assign');
var r = obj('t', target)[key('k2', 'p')];
flush('read ' + r);
target[key('k3', 'p')] += (log.push('rhs'), 1);
flush('compound ' + target.p);
target[key('k4', 'p')]++;
flush('postfix ' + target.p);
print(key('k5', 'p') in obj('t', target));
flush('in');
delete target[key('k6', 'p')];
flush('delete ' + ('p' in target));

// Object literal computed keys convert in source order, interleaved with values.
var lit = { [key('a', 'A')]: (log.push('va'), 1), [key('b', 'B')]: (log.push('vb'), 2) };
flush('literal ' + Object.keys(lit).join(''));

// Accessing a property of null/undefined throws before the key is converted.
try { null[key('n', 'x')]; } catch (e) { log.push(e.name); }
flush('null base');
try { undefined[key('u', 'x')] = 1; } catch (e) { log.push(e.name); }
flush('undefined base');

// A key whose conversion throws stops the access.
var boom = { toString: function () { throw new SyntaxError('k'); } };
try { target[boom] = (log.push('rhs'), 1); } catch (e) { log.push(e.name); }
flush('throwing key');

// Symbol.toPrimitive on a key receives the "string" hint.
var hinted = {};
hinted[Symbol.toPrimitive] = function (h) { log.push('hint ' + h); return 'H'; };
var h = {};
h[hinted] = 1;
flush('hinted ' + Object.keys(h).join(''));
// A key may convert to a symbol.
var toSym = {};
toSym[Symbol.toPrimitive] = function () { return s; };
var hs = {};
hs[toSym] = 'through symbol';
print(hs[s] + ' ' + Object.keys(hs).length);

// String index access and `in` with numeric strings.
print('abc'[1] + 'abc'['1'] + String('abc'[1.0]) + String('abc'['01']) + String('abc'[-1]));
print('length' in Object('abc'));
print(Object.getOwnPropertyNames(Object('ab')).join(','));
