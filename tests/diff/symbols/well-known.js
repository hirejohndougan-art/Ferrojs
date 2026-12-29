// The well-known symbols and the protocols that read them.
const names = ['asyncIterator', 'hasInstance', 'isConcatSpreadable', 'iterator',
  'match', 'matchAll', 'replace', 'search', 'species', 'split', 'toPrimitive',
  'toStringTag', 'unscopables'];
print(names.map((n) => typeof Symbol[n] === 'symbol' && Symbol[n].description === 'Symbol.' + n).join());
const d = Object.getOwnPropertyDescriptor(Symbol, 'iterator');
print([d.writable, d.enumerable, d.configurable].join(' '));
Symbol.iterator = 'changed';
print(typeof Symbol.iterator);

// Symbol.toPrimitive gets the hint.
const hints = [];
const p = {
  [Symbol.toPrimitive](hint) {
    hints.push(hint);
    return hint === 'number' ? 7 : 'str';
  },
};
print([+p, `${p}`, p + '', p * 2].join(' '));
print(hints.join());

// A non-callable toPrimitive throws; undefined and null fall back.
try {
  +{ [Symbol.toPrimitive]: 1 };
} catch (e) {
  print('bad toPrimitive ' + e.name);
}
print(+{ [Symbol.toPrimitive]: undefined, valueOf() { return 3; } });
print(String({ [Symbol.toPrimitive]: null, toString() { return 'fallback'; } }));
try {
  +{ [Symbol.toPrimitive]() { return {}; } };
} catch (e) {
  print('object result ' + e.name);
}

// Symbol.iterator drives for-of and spread.
const iterable = {
  *[Symbol.iterator]() {
    yield 'x';
    yield 'y';
  },
};
print([...iterable].join());
const it = iterable[Symbol.iterator]();
print([it.next().value, it.next().value, it.next().done].join());

// Symbol.toStringTag in Object.prototype.toString.
const tagged = { [Symbol.toStringTag]: 'Custom' };
print(Object.prototype.toString.call(tagged));
print(Object.prototype.toString.call(Symbol('t')));
print(Object.prototype.toString.call({ [Symbol.toStringTag]: 5 }));
class Tagged {
  get [Symbol.toStringTag]() { return 'FromGetter'; }
}
print(String(new Tagged()));
print(Symbol.prototype[Symbol.toStringTag]);

// Symbol.prototype[@@toPrimitive].
const tp = Symbol.prototype[Symbol.toPrimitive];
const s = Symbol('prim');
print([typeof tp, tp.call(s) === s, tp.call(Object(s)) === s, tp.name, tp.length].join(' '));
const tpd = Object.getOwnPropertyDescriptor(Symbol.prototype, Symbol.toPrimitive);
print([tpd.writable, tpd.enumerable, tpd.configurable].join(' '));

// The description getter.
const dd = Object.getOwnPropertyDescriptor(Symbol.prototype, 'description');
print([typeof dd.get, dd.set, dd.enumerable, dd.configurable].join(' '));
print(dd.get.call(Object(Symbol('boxed'))));
try {
  dd.get.call('nope');
} catch (e) {
  print('description ' + e.name);
}
