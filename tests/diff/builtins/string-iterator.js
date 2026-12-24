// String iterators (%StringIteratorPrototype%, ECMA-262 §22.1.5): every
// way a string reaches GetIterator except spread, which FerroJS reads by
// code point without an iterator object.
const s = 'a\u{1F600}b';
print('has @@iterator: ' + (Symbol.iterator in String.prototype));
print('typeof: ' + typeof String.prototype[Symbol.iterator]);

const it = s[Symbol.iterator]();
const steps = [];
for (let r = it.next(); !r.done; r = it.next()) steps.push(r.value.length);
print('steps: ' + steps.join(','));
print('done stays done: ' + it.next().done + ' ' + String(it.next().value));
print('iterator is iterable: ' + (it[Symbol.iterator]() === it));
print('toStringTag: ' + Object.prototype.toString.call(it));
const proto = Object.getPrototypeOf(it);
print('next on a non-iterator: ' + (() => {
  try {
    proto.next.call({});
    return 'ok';
  } catch (e) {
    return e.name;
  }
})());

// Destructuring a string.
const [c1, c2, c3, c4] = s;
print('destructure: ' + [c1, c2, c3, c4].map(String).join('|'));
const [head, ...tail] = 'xyz';
print('rest: ' + head + ' ' + tail.join(''));

// String objects and yield*.
print('String object spread: ' + [...Object('pq')].join(','));
const g = function* () {
  yield* 'ok';
};
print('yield*: ' + [...g()].join(','));

// The iterator reads the string once: ToString of the receiver happens
// when @@iterator is called.
const obj = {
  toString() {
    return 'mn';
  },
};
const fromObj = String.prototype[Symbol.iterator].call(obj);
print('generic receiver: ' + fromObj.next().value + fromObj.next().value);
try {
  String.prototype[Symbol.iterator].call(null);
} catch (e) {
  print('null receiver: ' + e.name);
}
