// Spread in object literals (CopyDataProperties).

function keysOf(o) {
  var out = [];
  var ks = Object.getOwnPropertyNames(o);
  for (var i = 0; i < ks.length; i++) out.push(ks[i]);
  return out.join(',');
}
var log = [];
function key(k) { log.push('key ' + k); return k; }
function val(v) { log.push('val ' + v); return v; }

// Spread copies own enumerable properties in order, getters run once.
var reads = 0;
var source = { a: 1, get b() { reads++; return 2; } };
Object.defineProperty(source, 'hidden', { value: 3, enumerable: false });
var spread = { z: 0, ...source, a: 'overridden' };
print(keysOf(spread) + ' ' + spread.a + ' ' + reads);
var sd = Object.getOwnPropertyDescriptor(spread, 'b');
print(('value' in sd) + ' ' + sd.value);

// Spread of null, undefined and primitives.
print(keysOf({ ...null, ...undefined, ...5, ...true }));
print(keysOf({ ...'hey' }));
print(JSON.stringify({ ...[10, 20] }));

// Spread copies symbol keys after string keys.
var s1 = Symbol('one');
var withSym = { [s1]: 'sym', str: 'str' };
var copied = { ...withSym };
print(copied[s1] + ' ' + keysOf(copied) + ' ' + Object.getOwnPropertySymbols(copied).length);

// Order of evaluation mixes spread, computed keys and values.
log = [];
var order = {
  [key('k1')]: val('v1'),
  ...(log.push('spread'), { s: 1 }),
  [key('k2')]: val('v2'),
};
print(log.join(' | '));

// Spread does not trigger setters on the new object or read the prototype.
var protoSet = { set x(v) { print('setter ran'); } };
var target = { __proto__: protoSet, ...{ x: 1 } };
print(Object.prototype.hasOwnProperty.call(target, 'x') + ' ' + target.x);
var inherited = Object.create({ fromProto: 1 });
inherited.own = 2;
print(keysOf({ ...inherited }));

