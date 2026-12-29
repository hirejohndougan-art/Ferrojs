// Async functions (task 1.12g): the forms they take, what they are as
// objects, and the edges of AsyncFunctionStart / Await: errors before the
// first await reject instead of throwing, `return` of a promise costs
// extra ticks, `await` looks up `then` only on non-native thenables.
const note = (s) => print(s);

// --- Forms -------------------------------------------------------------
async function decl() { return 'decl'; }
const expr = async function named() { return 'expr'; };
const arrow = async (x) => x * 2;
const arrowBody = async () => { return 'body'; };
const obj = {
  async method() { return 'method'; },
  async ['comp' + 'uted']() { return 'computed'; },
};
class K {
  async inst() { return 'inst ' + (this instanceof K); }
  static async stat() { return 'static ' + (this === K); }
}

// --- What an async function is -----------------------------------------
// (Names of computed-key methods are left to the corpus branches that fix
// them: hold/side-generator-corpus, hold/side-symbol-corpus.)
print([typeof decl, decl.length, arrow.length, decl.name, expr.name, obj.method.name,
  K.stat.name].join(' '));
print(['prototype' in decl, 'prototype' in arrow, 'prototype' in obj.method].join(' '));
print(Object.getPrototypeOf(decl) === Object.getPrototypeOf(arrow));
const FunctionProto = Object.getPrototypeOf(function () {});
print(Object.getPrototypeOf(decl) === FunctionProto);
print(Object.getPrototypeOf(Object.getPrototypeOf(decl)) === FunctionProto);
try {
  new decl();
  print('constructed');
} catch (e) {
  print('new async: ' + e.name);
}
try {
  new arrow(1);
} catch (e) {
  print('new async arrow: ' + e.name);
}
const p0 = decl();
print([p0 instanceof Promise, p0 === decl(), Object.getPrototypeOf(p0) === Promise.prototype].join(' '));

// --- Errors before the first await reject the promise ---------------------
function thrower() { throw new RangeError('default'); }
async function badDefault(a = thrower()) { note('body ran'); return a; }
let threwSync = false;
let r1;
try {
  r1 = badDefault();
} catch (e) {
  threwSync = true;
}
print('sync throw from default: ' + threwSync);
r1.catch((e) => note('default rejected ' + e.name));

async function badDestructure({ x }) { return x; }
badDestructure(null).catch((e) => note('destructure rejected ' + e.name));

async function earlyThrow() { note('early start'); throw new SyntaxError('early'); }
earlyThrow().catch((e) => note('early rejected ' + e.name));
note('after early call');

// --- Ordering: return value vs returned promise vs return await ----------
async function retValue() { return 1; }
async function retPromise() { return Promise.resolve(2); }
async function retAwait() { return await Promise.resolve(3); }
retPromise().then(() => note('retPromise settled'));
retAwait().then(() => note('retAwait settled'));
retValue().then(() => note('retValue settled'));
Promise.resolve()
  .then(() => note('tick 1'))
  .then(() => note('tick 2'))
  .then(() => note('tick 3'))
  .then(() => note('tick 4'));

// --- this and arguments in async arrows ----------------------------------
const holder = {
  tag: 'holder',
  run() {
    const inner = async () => this.tag + ' ' + arguments.length + ' ' + arguments[1];
    return inner('ignored');
  },
};
holder.run('a', 'b', 'c').then((v) => note('arrow captured ' + v));

// --- await on thenables -----------------------------------------------
const goodThenable = {
  then(resolve, reject) {
    note('thenable.then called, ' + typeof resolve + ' ' + typeof reject);
    resolve('thenable value');
  },
};
const throwingThenable = { then() { throw new TypeError('then threw'); } };
const lateThrow = {
  then(resolve) {
    resolve('first wins');
    throw new Error('ignored');
  },
};
let getterHits = 0;
const getterThenable = {
  get then() {
    getterHits++;
    return (res) => res('via getter');
  },
};
async function awaitThenables() {
  note('awaited ' + (await goodThenable));
  try {
    await throwingThenable;
  } catch (e) {
    note('thenable threw ' + e.name);
  }
  note('awaited ' + (await lateThrow));
  note('awaited ' + (await getterThenable) + ' hits ' + getterHits);
  note('plain ' + (await 5) + ' ' + (await undefined));
}
awaitThenables();

// --- A native promise is awaited without looking up `then` ----------------
const native = Promise.resolve('native');
let thenLookups = 0;
Object.defineProperty(native, 'then', {
  get() {
    thenLookups++;
    return Promise.prototype.then;
  },
});
// A promise whose `constructor` is not %Promise% is just a thenable.
const foreign = Promise.resolve('foreign');
foreign.constructor = function Other() {};
let foreignThen = 0;
const origThen = foreign.then;
foreign.then = function (a, b) {
  foreignThen++;
  return origThen.call(this, a, b);
};
async function awaitNative() {
  const a = await native;
  const b = await foreign;
  note(a + ' lookups ' + thenLookups + ', ' + b + ' calls ' + foreignThen);
}
awaitNative();

// --- Control flow across awaits -------------------------------------------
async function controlFlow() {
  const out = [];
  outer: for (let i = 0; i < 3; i++) {
    const js = [10, 20, 30];
    for (let n = 0; n < js.length; n++) {
      const j = js[n];
      if (j === 30) continue outer;
      out.push(i + await j);
      if (i === 2) break outer;
    }
  }
  switch (await 'b') {
    case 'a':
      out.push('a');
      break;
    case 'b':
      out.push('b');
    // falls through
    case 'c':
      out.push(await 'c');
      break;
    default:
      out.push('none');
  }
  let k = 0;
  do {
    k += await 1;
  } while (k < 3);
  out.push('k' + k);
  return out.join(',');
}
controlFlow().then((v) => note('control ' + v));

async function finallyOverride() {
  try {
    return await 'try';
  } finally {
    note('finally sees await ' + (await 'f'));
  }
}
finallyOverride().then((v) => note('finallyOverride ' + v));

async function finallyReturnWins() {
  try {
    throw new Error('lost');
  } finally {
    // eslint-disable-next-line no-unsafe-finally
    return await 'finally wins';
  }
}
finallyReturnWins().then((v) => note(v), () => note('should not reject'));

async function catchRethrow() {
  try {
    await Promise.reject(new TypeError('inner'));
  } catch (e) {
    await null;
    throw new RangeError('outer from ' + e.name);
  }
}
catchRethrow().catch((e) => note('rethrown ' + e.name + ' ' + e.message));

// --- await in expressions ----------------------------------------------
async function inExpressions() {
  const base = 'k';
  const o = { [base + (await 1)]: await 'v', s: (await { s: 2 }).s };
  const [a, { b = await 'dflt' }] = await [1, {}];
  const t = `${await 'x'}-${await 'y'}`;
  const sum = (await 1) + (await 2) * (await 3);
  const cond = (await false) ? 'yes' : await 'no';
  const args = Math.max(await 4, await 9, 2);
  const arr = [await 'p', ...(await ['q', 'r'])];
  return [Object.keys(o).join('/'), o.k1, o.s, a, b, t, sum, cond, args, arr.join('')].join(' ');
}
inExpressions().then((v) => note('expr ' + v));

// --- Methods, this, super --------------------------------------------
class Base {
  async greet() { return 'base'; }
}
class Derived extends Base {
  async greet() {
    const s = await super.greet();
    return s + '+derived';
  }
}
new Derived().greet().then((v) => note('super ' + v));
obj.method().then((v) => note(v));
obj.computed().then((v) => note(v));
new K().inst().then((v) => note(v));
K.stat().then((v) => note(v));
expr().then((v) => note(v));
arrow(21).then((v) => note('arrow ' + v));
arrowBody().then((v) => note(v));

// --- Many concurrent async functions interleave by tick -------------------
async function worker(name, steps) {
  for (let i = 0; i < steps; i++) {
    await null;
    note(name + i);
  }
  return name;
}
worker('A', 3);
worker('B', 2);
worker('C', 1);

// --- Recursion through async calls ------------------------------------
async function fib(n) {
  return n < 2 ? n : (await fib(n - 1)) + (await fib(n - 2));
}
fib(8).then((v) => note('fib ' + v));

print('script end');
