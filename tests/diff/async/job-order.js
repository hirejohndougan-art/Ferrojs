// Promise job order in detail (tasks 1.14 and 1.12g): how many jobs each
// kind of settlement takes, `finally` overriding or passing results,
// thenable adoption, `withResolvers`, and await interleaving between async
// functions. Every line is printed as it happens, so a difference shows
// where the order first goes wrong.

// --- Two independent chains take turns, one job each. ---
Promise.resolve().then(() => print('A1')).then(() => print('A2')).then(() => print('A3'));
Promise.resolve().then(() => print('B1')).then(() => print('B2')).then(() => print('B3'));

// --- Non-callable handlers pass values and reasons through. ---
Promise.resolve('kept').then(null, 42).then('x').then((v) => print('pass value ' + v));
Promise.reject('why').then(undefined, {}).then(5, (r) => print('pass reason ' + r));

// --- `finally`: its return value is ignored, a throw or rejection wins. ---
Promise.resolve('orig').finally(() => 'ignored').then((v) => print('finally keeps ' + v));
Promise.reject('origR').finally(() => 'ignored').catch((r) => print('finally keeps reason ' + r));
Promise.resolve('orig').finally(() => {
  throw new RangeError('fin');
}).catch((e) => print('finally throw wins ' + e.name));
Promise.resolve('orig').finally(() => Promise.reject('finR')).catch((r) => print('finally rejection wins ' + r));
Promise.resolve('slow').finally(() => Promise.resolve('waited')).then((v) => print('finally waited, keeps ' + v));
let finallyArgs = -1;
Promise.resolve(1).finally(function () {
  finallyArgs = arguments.length;
}).then(() => print('finally got ' + finallyArgs + ' arguments'));

// --- Identity: resolve returns the same promise, reject wraps it. ---
const base = Promise.resolve(7);
print('resolve same ' + (Promise.resolve(base) === base));
const wrapped = Promise.reject(base);
print('reject wraps ' + (wrapped !== base));
wrapped.catch((r) => print('reject reason is the promise ' + (r === base)));

// --- The executor: a throw rejects, a throw after settling is ignored. ---
new Promise(() => {
  throw new TypeError('exec');
}).catch((e) => print('executor throw ' + e.name));
new Promise((resolve, reject) => {
  reject('first');
  throw new Error('later');
}).catch((r) => print('executor settled ' + r));
let resolverInfo = '';
new Promise((resolve, reject) => {
  resolverInfo = resolve.length + ' ' + reject.length + ' ' + typeof resolve + ' [' + resolve.name + ']';
  resolve();
});
print('resolvers ' + resolverInfo);

// --- Thenables: `then` is read once, called in a job, first call wins. ---
let thenReads = 0;
const counted = {
  get then() {
    thenReads++;
    return function (res, rej) {
      print('counted.then called');
      res('C');
      rej('ignored');
      res('ignored too');
    };
  }
};
Promise.resolve(counted).then((v) => print('counted ' + v + ' reads ' + thenReads));
print('then read synchronously ' + thenReads);

const asyncThenable = {
  then(res) {
    print('asyncThenable.then');
    Promise.resolve().then(() => res('late'));
  }
};
new Promise((r) => r(asyncThenable)).then((v) => print('asyncThenable ' + v));

const throwingAfterResolve = {
  then(res) {
    res('ok');
    throw new Error('after');
  }
};
Promise.resolve(throwingAfterResolve).then((v) => print('throw after resolve ' + v));

// A promise resolved with another promise takes two extra jobs.
let inner;
const outer = new Promise((r) => {
  inner = Promise.resolve('in');
  r(inner);
});
print('outer is a different promise ' + (outer !== inner));
outer.then((v) => print('outer adopted ' + v));
Promise.resolve().then(() => print('tick 1')).then(() => print('tick 2')).then(() => print('tick 3'));

// --- Errors keep their identity down the chain. ---
const marker = new SyntaxError('m');
Promise.resolve().then(() => {
  throw marker;
}).then(() => print('skipped')).catch((e) => print('same error ' + (e === marker)));

// --- Built-in checks. ---
try {
  Promise.prototype.then.call({}, () => {});
} catch (e) {
  print('then on non-promise ' + e.name);
}
try {
  new Promise(5);
} catch (e) {
  print('non-callable executor ' + e.name);
}
print('lengths ' + Promise.length + ' ' + Promise.prototype.then.length + ' ' +
  Promise.prototype.catch.length + ' ' + Promise.prototype.finally.length);

// `catch` calls `this.then` by name.
const spied = Promise.reject('spy');
spied.then = function (a, b) {
  print('catch called then with ' + typeof a + ' ' + typeof b);
  return Promise.prototype.then.call(this, a, b);
};
spied.catch((r) => print('spied ' + r));

// --- withResolvers. (`Promise.try` is left out: Node 22 lacks it.) ---
const wr = Promise.withResolvers();
wr.promise.catch((r) => print('withResolvers reject ' + r));
wr.reject('nope');
wr.resolve('too late');

// --- Await: interleaving and how many jobs it takes. ---
async function counter(name, n) {
  for (let i = 0; i < n; i++) {
    await null;
    print(name + i);
  }
  return name + ' done';
}
counter('x', 3).then(print);
counter('y', 3).then(print);

async function awaitsPromise() {
  await Promise.resolve();
  print('await native promise resumed');
}
async function awaitsThenable() {
  await { then(r) { r(); } };
  print('await thenable resumed');
}
awaitsThenable();
awaitsPromise();

async function returnsPromise() {
  return Promise.resolve('rp');
}
async function returnsValue() {
  return 'rv';
}
returnsPromise().then(print);
returnsValue().then(print);

async function throwsEarly() {
  throw new URIError('early');
}
const early = throwsEarly();
print('async throw before await returns a promise ' + (early instanceof Promise));
early.catch((e) => print('early ' + e.name));

async function awaitRejected() {
  try {
    await Promise.reject(new TypeError('r'));
    return 'not here';
  } catch (e) {
    return 'caught ' + e.name;
  }
}
awaitRejected().then(print);

// Jobs queued from inside a job run after the ones already queued.
Promise.resolve().then(() => {
  print('outer job');
  Promise.resolve().then(() => print('nested job'));
});
Promise.resolve().then(() => print('sibling job'));

print('script end');
