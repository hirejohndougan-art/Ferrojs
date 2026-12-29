// `o.name` and `o.name = v` with name constants (interned atoms): the
// interpreter's fast path for plain names, and the names it must leave
// to the general path (array indices, `length`, `__proto__`, names of
// built-ins, long and non-ASCII names), side by side.

function tryStrict(f) {
  'use strict';
  try {
    f();
    return 'ok';
  } catch (e) {
    return e.name;
  }
}

// Own, inherited and shadowed data properties.
const base = { inherited: 1, shadowed: 2 };
const o = Object.create(base);
o.own = 3;
o.shadowed = 4;
print([o.own, o.inherited, o.shadowed, base.shadowed, o.missing].join());
o.inherited = 5;
print([o.inherited, base.inherited, Object.keys(o).join('/')].join());

// Getters and setters, own and inherited: the receiver is the base.
const proto = {
  get both() {
    return 'get:' + this.tag;
  },
  set both(v) {
    this.log = (this.log || '') + v;
  },
  set onlySet(v) {
    this.seen = v;
  },
  get onlyGet() {
    return this.tag;
  },
};
const child = Object.create(proto);
child.tag = 'c';
child.both = 'x';
child.both = 'y';
child.onlySet = 7;
print([child.both, child.log, child.seen, child.onlySet, child.onlyGet].join());
print(Object.prototype.hasOwnProperty.call(child, 'both'));
child.onlyGet = 'ignored';
print([child.onlyGet, tryStrict(function () { 'use strict'; child.onlyGet = 1; })].join());

// A counter through an accessor, as in the benchmark.
const counter = { v: 0, get x() { return this.v; }, set x(a) { this.v = a; } };
for (let i = 0; i < 100; i++) counter.x = counter.x + 1;
print(counter.x);

// Refusals: non-writable own and inherited, frozen, not extensible.
const ro = {};
Object.defineProperty(ro, 'fixed', { value: 1, writable: false });
const roChild = Object.create(ro);
ro.fixed = 2;
roChild.fixed = 3;
print([ro.fixed, roChild.fixed, Object.keys(roChild).length].join());
print([
  tryStrict(function () { 'use strict'; ro.fixed = 2; }),
  tryStrict(function () { 'use strict'; roChild.fixed = 3; }),
].join());
const frozen = Object.freeze({ a: 1 });
frozen.a = 2;
frozen.b = 3;
print([frozen.a, frozen.b, tryStrict(function () { 'use strict'; frozen.a = 2; }), tryStrict(function () { 'use strict'; frozen.b = 3; })].join());
const sealed = Object.preventExtensions({ a: 1 });
sealed.a = 2;
sealed.added = 1;
print([sealed.a, sealed.added, tryStrict(function () { 'use strict'; sealed.added = 1; })].join());

// Names that are array indices, or look like them.
const idx = {};
idx['0'] = 'zero';
idx['01'] = 'leading zero';
idx['4294967294'] = 'last index';
idx['4294967295'] = 'not an index';
idx['-1'] = 'negative';
print([idx[0], idx['01'], idx[4294967294], idx['4294967295'], idx[-1]].join());
print(Object.keys(idx).join('|'));
const arr = [1, 2, 3];
arr['1'] = 'one';
arr.extra = 'e';
print([arr[1], arr.extra, arr.length, arr['length']].join());
arr.length = 1;
print([arr.length, arr.join()].join());

// `length` elsewhere: a string, a function, an ordinary object.
function three(a, b, c) {}
const withLength = { length: 'own' };
print(['abc'.length, three.length, withLength.length].join());
withLength.length = 'changed';
print(withLength.length);

// Names of built-ins on objects that aren't their holders.
const lookalike = { call: 1, at: 2, constructor: 3, concat: 4, keys: 5 };
lookalike.apply = 6;
print([lookalike.call, lookalike.at, lookalike.constructor, lookalike.concat, lookalike.keys, lookalike.apply].join());
print([typeof three.call, typeof [].concat, typeof ({}).constructor].join());

// Long names (past the short-name buffer) and non-ASCII names.
const odd = {};
odd.aPropertyNameLongerThanTwentyFourUnits = 'long';
odd.π = 3.14;
odd.ñandú = 'bird';
odd['日本'] = 'two-byte';
odd.$_ = 'sigils';
print([odd.aPropertyNameLongerThanTwentyFourUnits, odd.π, odd.ñandú, odd.日本, odd.$_].join());
print(Object.keys(odd).join('|'));

// The same name as a constant and as a computed string.
const mixed = {};
const key = 'comp' + 'uted';
mixed[key] = 1;
mixed.computed += 1;
mixed['comp' + 'uted'] *= 10;
print([mixed.computed, mixed[key]].join());

// Primitive bases go through their prototypes.
String.prototype.extraName = 'from proto';
print(['s'.extraName, (5).toFixed(1), true.toString()].join());
delete String.prototype.extraName;
print(['s'.extraName === undefined, tryStrict(function () { 'use strict'; 's'.extraName = 1; })].join());

// Functions' own names.
function named() {}
named.custom = 'c';
print([named.name, typeof named.prototype, named.custom].join());
