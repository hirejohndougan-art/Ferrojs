// SetFunctionName for object literal members under computed keys: the
// name is only known at run time.
const s = Symbol('sym');
const blank = Symbol();
const key = 'dyn';
const o = {
  [s]() {},
  [blank]() {},
  [key]() {},
  [key + 2]: function () {},
  [key + 3]: () => {},
  [key + 4]: (function () {}),
  [key + 5]: function named() {},
  [key + 6]: class {},
  *[key + 7]() {},
  async [key + 8]() {},
  [1 + 1]() {},
};
print([o[s].name, o[blank].name === '', o[key].name].join('|'));
print([2, 3, 4, 5, 6, 7, 8].map((n) => o[key + n].name).join('|'));
print(o[2].name);

// Accessors: "get [desc]" and "set name", still enumerable.
const acc = {
  get [s]() { return 'g'; },
  set [s](v) {},
  get [key]() { return 'h'; },
};
const d = Object.getOwnPropertyDescriptor(acc, s);
print([d.get.name, d.set.name, d.enumerable, d.configurable].join('|'));
const d2 = Object.getOwnPropertyDescriptor(acc, key);
print([d2.get.name, d2.set === undefined, d2.enumerable, acc[key]].join('|'));

// The members stay enumerable, writable data properties, in order.
const order = { a: 1, [key]() {}, b: 2, [s]: () => {}, c: 3 };
print(Object.keys(order).join());
const pd = Object.getOwnPropertyDescriptor(order, key);
print([pd.writable, pd.enumerable, pd.configurable].join('|'));
print(Object.getOwnPropertySymbols(order).length);

// A method is not a constructor; an anonymous function expression is.
try {
  new o[key]();
} catch (e) {
  print('method ' + e.name);
}
print(typeof new o[key + 2]());

// The key is converted once, and a function name is not rewritten later.
let conversions = 0;
const counted = { toString() { conversions += 1; return 'once'; } };
const c = { [counted]: function () {} };
print([c.once.name, conversions].join('|'));
const keep = { [key]: function () {} };
keep[key + 'x'] = keep[key];
print(keep[key + 'x'].name);
