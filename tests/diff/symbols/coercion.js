// Implicit conversion of a symbol to a string or number throws.
const s = Symbol('c');
const attempts = [
  ['concat', () => '' + s],
  ['template', () => `${s}`],
  ['unary plus', () => +s],
  ['minus', () => s - 1],
  ['compare', () => s < 1],
  ['bitwise', () => s | 0],
  ['concat method', () => 'a'.concat(s)],
  ['Number', () => Number(s)],
  ['index', () => [1, 2][s]],
];
attempts.forEach(([name, f]) => {
  try {
    const v = f();
    print(name + ' ok ' + String(v));
  } catch (e) {
    print(name + ' ' + e.name);
  }
});

// Explicit and boolean conversions are fine.
print([String(s), Boolean(s), !s, s ? 'truthy' : 'falsy'].join(' '));
print([s == s, s === s, s == Object(s), s === Object(s)].join(' '));
print([s == 'Symbol(c)', s != 'Symbol(c)'].join(' '));

// Symbol wrappers.
const w = Object(s);
print([typeof w, w instanceof Symbol, w.valueOf() === s, w.description].join(' '));
print([w.toString(), Object(s) === Object(s)].join(' '));
try {
  print('' + w);
} catch (e) {
  print('wrapper concat ' + e.name);
}

// thisSymbolValue rejects non-symbols.
[1, 'str', {}, undefined].forEach((v) => {
  try {
    Symbol.prototype.toString.call(v);
    print('toString ok');
  } catch (e) {
    print('toString ' + e.name);
  }
});
try {
  Symbol.prototype.valueOf.call({});
} catch (e) {
  print('valueOf ' + e.name);
}

// Property access on a primitive symbol goes through Symbol.prototype.
Symbol.prototype.extra = function () {
  return typeof this;
};
print(s.extra());
print(s.constructor === Symbol);

// JSON ignores symbol values and symbol keys.
print(JSON.stringify({ a: s, [s]: 1, b: [s] }));
print(JSON.stringify(s) === undefined);
