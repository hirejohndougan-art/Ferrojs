// Property enumeration order (OrdinaryOwnPropertyKeys, EnumerateObjectProperties):
// array indices ascending, then string keys in creation order, then symbols.
// Every way of listing keys must agree on that order. for-in is checked
// separately in for-in-order.js.

// Integer-like keys come first, ascending, whatever order they were added in.
const mixed = {};
mixed.z = 1;
mixed[10] = 1;
mixed.a = 1;
mixed[2] = 1;
mixed['1'] = 1;
mixed[0] = 1;
print(Object.keys(mixed).join());
print(JSON.stringify(mixed));
print(Object.entries(mixed).map(e => e[0]).join());
print(Object.values({ b: 'b', 1: 'one', a: 'a', 0: 'zero' }).join());

// Strings that look like numbers but are not canonical array indices keep
// creation order with the other string keys.
const notIndex = {};
notIndex['01'] = 1;
notIndex['-1'] = 1;
notIndex['1.5'] = 1;
notIndex['4294967295'] = 1; // 2**32 - 1 is not an array index
notIndex['4294967294'] = 1; // the largest array index
notIndex[' 3'] = 1;
notIndex['3'] = 1;
print(Object.keys(notIndex).join('|'));

// Deleting a key and adding it back moves it to the end.
const re = { a: 1, b: 2, c: 3 };
delete re.a;
re.a = 4;
print(Object.keys(re).join());
print(JSON.stringify(re));

// Changing a value or redefining an existing key keeps its place.
const keep = { a: 1, b: 2, c: 3 };
keep.a = 10;
Object.defineProperty(keep, 'b', { value: 20 });
print(JSON.stringify(keep));

// Symbols are skipped by keys, for-in and JSON, but listed last by
// getOwnPropertySymbols, in creation order.
const s1 = Symbol('s1');
const s2 = Symbol('s2');
const withSyms = { [s2]: 1, b: 1, 5: 1, [s1]: 1, a: 1 };
print(Object.keys(withSyms).join());
print(Object.getOwnPropertyNames(withSyms).concat(Object.getOwnPropertySymbols(withSyms)).map(String).join());
print(Object.getOwnPropertySymbols(withSyms).map(String).join());
print(Object.getOwnPropertyNames(withSyms).join());

// Non-enumerable keys are skipped by keys and for-in but listed by
// getOwnPropertyNames in their place.
const hidden = { a: 1 };
Object.defineProperty(hidden, 'h', { value: 1, enumerable: false });
hidden.b = 1;
print(Object.keys(hidden).join());
print(Object.getOwnPropertyNames(hidden).join());

// Arrays: indices ascending (holes skipped), then other keys.
const arr = [];
arr[3] = 'd';
arr.extra = 'x';
arr[0] = 'a';
arr[1] = 'b';
print(Object.keys(arr).join());
print(Object.getOwnPropertyNames(arr).join());
print(JSON.stringify(arr));
const holes = [1, , 3];
print(Object.keys(holes).join());
print(String(1 in holes));

// Object.assign and rest copy in the same order. (Object spread is not
// supported yet; add it here when it is.)
const src = { b: 1, 2: 1, a: 1, 1: 1 };
print(Object.keys(Object.assign({}, src)).join());
const { a: _ignored, ...restKeys } = src;
print(Object.keys(restKeys).join());
print(Object.keys(Object.assign({ z: 0, a: 0 }, src)).join());

// Object.assign reads getters in key order.
const log = [];
const getters = {
  get b() { log.push('b'); return 1; },
  1: 'data',
  get a() { log.push('a'); return 1; },
};
// (Accessors under array-index keys don't exist yet, D-055 known gaps.)
print(Object.keys(Object.assign({}, getters)).join());
print(log.join());

// String wrapper objects list their indices first.
const str = new String('hi');
str.extra = 1;
print(Object.keys(str).join());

// Functions and classes: static members in definition order.
class C {
  static b() {}
  static a = 1;
  static 3() {}
}
print(Object.keys(C).join());
print(Object.getOwnPropertyNames(C).filter(k => k !== 'length' && k !== 'name' && k !== 'prototype').join());

// Methods on a class prototype are non-enumerable.
class D { m() {} get g() { return 1; } }
print(Object.keys(D.prototype).length);

// JSON.parse keeps the same order, and JSON.stringify with a replacer
// array uses the replacer's order.
const parsed = JSON.parse('{"b":1,"2":1,"a":1,"1":1}');
print(Object.keys(parsed).join());
print(JSON.stringify(parsed, ['a', 'b', '1']));

// Many keys: order still holds past any small-object threshold.
const many = {};
for (let i = 0; i < 40; i++) many['k' + (39 - i)] = i;
many[7] = 'seven';
many[3] = 'three';
const mk = Object.keys(many);
print(mk.slice(0, 4).join() + '...' + mk.slice(-2).join() + ' ' + mk.length);
delete many.k20;
many.k20 = 'again';
print(Object.keys(many).slice(-2).join());
