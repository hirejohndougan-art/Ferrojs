// Generators driven by hand (task 1.12f): next, return, throw, yield*,
// finally blocks and the objects involved.
function* counter(limit) {
  let n = 0;
  try {
    while (n < limit) {
      const step = yield n;
      n += step === undefined ? 1 : step;
    }
    return 'limit';
  } finally {
    print('counter cleanup at ' + n);
  }
}

const c = counter(10);
print(c.next().value, c.next().value, c.next(5).value);
const r = c.return('early');
print(r.value, r.done, c.next().done);

function* guarded() {
  for (;;) {
    try {
      yield 'waiting';
    } catch (e) {
      print('guarded caught ' + e);
      return 'recovered';
    }
  }
}
const g = guarded();
g.next();
const t = g.throw('oops');
print(t.value, t.done);

function* inner() {
  const got = yield 'inner-1';
  print('inner received ' + got);
  return 'inner-result';
}
function* outer() {
  const res = yield* inner();
  yield 'outer saw ' + res;
}
const o = outer();
print(o.next().value);
print(o.next('hello').value);
print(o.next().done);

let sum = 0;
for (let it = counter(4), x; !(x = it.next()).done; ) sum += x.value;
print('sum ' + sum);

const [first, second] = counter(3);
print(first, second);

const proto = Object.getPrototypeOf(counter);
print(typeof proto, proto === Object.getPrototypeOf(function* () {}));
print(Object.getPrototypeOf(c) === counter.prototype);
print(counter.prototype.hasOwnProperty('constructor'));
try {
  new counter(1);
} catch (e) {
  print(e instanceof TypeError);
}
