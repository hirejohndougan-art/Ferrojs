// Async functions (task 1.12g) where they meet the other Phase 1 lanes:
// classes, arguments objects, bound functions, generators, Array methods.
const say = (...a) => print(a.join(' '));

class A {
  constructor(x) { this.x = x; }
  async get(n) { return this.x + (await n); }
  static async make(x) { await null; return new this(x); }
  async args() { await 0; return arguments.length + ':' + arguments[1]; }
  arrow() { return async (n) => { await n; return this.x * n; }; }
  async ['computed' + 1](a = this.x, ...rest) { await a; return a + rest.length; }
}
class B extends A {
  constructor(x) { super(x); this.later = (async () => { await 1; return this.x; })(); }
  async get(n) { return 'B' + (await super.get(n)); }
  async fail() { await 0; return super.missing(); }
}

const b = new B(5);
b.get(2).then((v) => say('super method', v));
b.later.then((v) => say('this in arrow of derived constructor', v));
b.args(1, 2, 3).then((v) => say('arguments', v));
b.arrow()(3).then((v) => say('method arrow', v));
b.computed1(undefined, 1, 2).then((v) => say('defaults and rest', v));
b.fail().catch((e) => say('fail', e instanceof TypeError));
B.make(9).then((o) => say('static', o instanceof B, o.x));

// Mapped arguments keep their aliasing over an await.
async function mapped(a, b) {
  arguments[0] = 10;
  await 0;
  say('mapped', a, arguments[0]);
  a = 11;
  await 0;
  say('mapped', a, arguments[0]);
  delete arguments[0];
  await 0;
  a = 12;
  say('unmapped', a, arguments[0], b, arguments[1]);
  Object.freeze(arguments);
  await 0;
  b = 13;
  say('frozen', b, arguments[1]);
}
mapped(1, 2);

// call, apply and bind.
async function who(...a) { await 0; return [this.name, a.join('-')].join(' '); }
who.call({ name: 'call' }, 1, 2).then(say);
who.apply({ name: 'apply' }, [3, 4]).then(say);
const bound = who.bind({ name: 'bind' }, 5);
bound(6).then(say);
say(who.name, who.length, bound.name, 'prototype' in who);
say(Object.prototype.toString.call(who), Object.prototype.toString.call(bound));
say(Object.getPrototypeOf(who) === Object.getPrototypeOf(async () => {}));
try { new who(); } catch (e) { say('new', e instanceof TypeError); }
try { new bound(); } catch (e) { say('new bound', e instanceof TypeError); }

// Array methods with async callbacks; destructuring; spread.
const out = [];
[3, 1, 2].map(async (v, i) => { await v; out.push(v * i); return v; })
  .forEach((p, i) => p.then((v) => say('map', i, v)));
(async ([x, { y = 7, ...r }], ...[z]) => {
  const { [await 'k']: k, ...rest } = await { k: 1, l: 2, m: 3 };
  return JSON.stringify({ x, y, r, z, k, rest });
})([1, { q: 2 }], 3).then((v) => say(v, out.join()));
(async () => Math.max(...(await [1, 5, 3]), await 4))().then((v) => say('spread', v));

// Generators and async functions in each other.
function* gen() { const f = async (v) => (await v) + 1; yield f(1); yield f(2); }
(async () => {
  const it = gen();
  let step, sum = 0;
  while (!(step = it.next()).done) sum += await step.value;
  say('generator', sum);
})();

// Thenables, wrappers, finally and loops.
(async () => {
  for (let i = 0; i < 3; i++) {
    try {
      if (i === 1) throw new RangeError('one');
      say('loop', i, await { then(r) { r(new Number(i).valueOf()); } });
      if (i === 2) return 'returned';
    } catch (e) {
      say('caught', String(e), await i);
    } finally {
      await 0;
      say('finally', i);
    }
  }
})().then(say);

// Labels and switch around await; compound assignment order.
(async () => {
  let t = 1;
  t += await (t = 5, 2);
  outer: for (;;) { switch (await t) { case 3: break outer; default: t = 3; } }
  const o = { [Symbol.toPrimitive]: (h) => h };
  say('compound', t, `${await o}`, (await o) + '');
})();
Promise.reject(new Error('x')).catch(async (e) => { await 0; return e.message; }).then((m) => say('catch', m));
