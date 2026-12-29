// Where generator functions can appear and what they see: declarations,
// expressions, object and class methods (static, computed, symbol-named),
// `this`, `arguments`, default parameters, closures, and yield precedence.
// No for-of here: FerroJS main does not run it yet (spread, destructuring
// and hand-driven next() stand in).

// Methods in object literals and classes.
const sym = Symbol('gen');
const obj = {
  base: 10,
  *plain(n) {
    for (let i = 0; i < n; i++) yield this.base + i;
  },
  *['comp' + 'uted']() {
    yield 'computed';
  },
  *[sym]() {
    yield 'symbol-named';
  },
};
print([...obj.plain(3)].join(','));
print([...obj.computed(), ...obj[sym]()].join(','));

class Bag {
  constructor(items) {
    this.items = items;
  }
  *[Symbol.iterator]() {
    yield* this.items;
  }
  *pairs() {
    for (let i = 0; i < this.items.length; i++) yield i + '=' + this.items[i];
  }
  static *count(n) {
    while (n > 0) yield n--;
  }
}
const bag = new Bag(['x', 'y']);
print([...bag].join() + ' ' + [...bag.pairs()].join() + ' ' + [...Bag.count(3)].join());

// Generator method names, lengths and prototypes.
print([obj.plain.name, obj.computed.name, obj[sym].name, Bag.count.name].join(','));
print([obj.plain.length, Bag.prototype.pairs.length].join(','));
print(typeof obj.plain.prototype + ' ' + obj.plain.hasOwnProperty('prototype'));
try {
  new obj.plain(1);
} catch (e) {
  print('new on generator method: ' + e.name);
}

// A generator expression, named and anonymous.
const anon = function* () {
  yield 'anon';
};
const named = function* fact(n) {
  if (n <= 1) {
    yield 1;
    return;
  }
  const [prev] = fact(n - 1);
  yield n * prev;
};
print(anon.name + ' ' + named.name + ' ' + [...anon()].join() + ' ' + [...named(5)].join());

// `this` is bound when the generator object is created, not when next runs.
function* whoAmI() {
  yield this && this.tag;
}
const holder = { tag: 'holder', whoAmI };
const it1 = holder.whoAmI();
const other = { tag: 'other', next: it1.next };
print(other.next.call(it1).value);
print(String(whoAmI.call({ tag: 'called' }).next().value));

// `arguments` inside a generator, and mapped/unmapped behaviour.
function* args(a, b) {
  yield arguments.length;
  a = 'changed';
  yield arguments[0];
  yield [...arguments].join('+');
}
print([...args(1, 2, 3)].join(' '));

// Default parameters run when the generator is called, before the first
// next(); the body waits until next().
const order = [];
function* withDefaults(a = order.push('default a'), b = a + 1) {
  order.push('body');
  yield [a, b].join();
}
const wd = withDefaults();
order.push('created');
order.push(wd.next().value);
print(order.join(' | '));

// A throwing default parameter throws from the call itself.
function* badDefault(x = (() => {
  throw new SyntaxError('param');
})()) {
  yield x;
}
try {
  badDefault();
  print('no throw at call');
} catch (e) {
  print('default threw at call: ' + e.name);
}

// Closures over loop variables in generators.
function* closures() {
  for (let i = 0; i < 3; i++) yield () => i;
}
print([...closures()].map((f) => f()).join(','));

// Generator objects are independent; each has its own locals.
function* counter() {
  let n = 0;
  while (true) n = (yield n) ?? n + 1;
}
const c1 = counter();
const c2 = counter();
c1.next();
c2.next();
c1.next();
c1.next(10);
print([c1.next().value, c2.next().value].join(','));

// yield precedence: yield is an AssignmentExpression, lower than comma;
// `yield yield x` nests; yield with no operand yields undefined.
function* precedence() {
  const a = yield 1, b = 2;
  print('a=' + a + ' b=' + b);
  const inner = yield yield 'nested';
  print('inner=' + inner);
  const arr = [yield, yield 'after-empty'];
  print('arr=' + arr.join('/'));
  const sum = (yield 'left') + (yield 'right');
  print('sum=' + sum);
  return (yield 'cond') ? 'truthy' : 'falsy';
}
const p = precedence();
const pv = [];
let pr = p.next();
let feed = 0;
while (!pr.done) {
  pv.push(String(pr.value));
  pr = p.next('f' + feed++);
}
print(pv.join(',') + ' => ' + pr.value);

// `yield` is an ordinary property name, even inside a generator.
var yield_ = { yield: 'prop' };
function* propName() {
  yield yield_.yield;
  yield { yield: 1 }.yield;
}
print([...propName()].join());

// Spread, destructuring and Array.prototype methods over generators.
function* nums() {
  yield 3;
  yield 1;
  yield 2;
}
const [first, ...rest] = nums();
print(first + ' ' + rest.join() + ' ' + Math.max(...nums()) + ' ' + [...nums()].sort().join(''));

// The prototype chain: generator function -> %GeneratorFunction.prototype%,
// generator object -> fn.prototype -> %GeneratorPrototype% ->
// %IteratorPrototype%.
const GenProto = Object.getPrototypeOf(nums.prototype);
const IterProto = Object.getPrototypeOf(GenProto);
const genObj = nums();
print(
  [
    Object.getPrototypeOf(genObj) === nums.prototype,
    typeof GenProto.next,
    typeof GenProto.return,
    typeof GenProto.throw,
    IterProto[Symbol.iterator].call(genObj) === genObj,
    genObj[Symbol.iterator]() === genObj,
    Object.getPrototypeOf(nums) === Object.getPrototypeOf(Bag.count),
    nums.prototype.constructor === undefined,
  ].join(','),
);

// If fn.prototype isn't an object, new generator objects use
// %GeneratorPrototype%.
function* swapped() {
  yield 'swapped';
}
swapped.prototype = null;
const sw = swapped();
print((Object.getPrototypeOf(sw) === GenProto) + ' ' + sw.next().value);

// next/return/throw called on something that isn't a generator.
['next', 'return', 'throw'].forEach((name) => {
  try {
    GenProto[name].call({}, 1);
    print(name + ' did not throw');
  } catch (e) {
    print(name + ' on plain object: ' + e.name);
  }
});
