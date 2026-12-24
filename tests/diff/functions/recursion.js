// Recursion, mutual recursion, closures that outlive their frames, and
// `this` in functions and arrows. Written without array literals so it
// runs before task 1.12b.

function fib(n) {
  return n < 2 ? n : fib(n - 1) + fib(n - 2);
}
print(fib(20));

function isEven(n) {
  return n === 0 ? true : isOdd(n - 1);
}
function isOdd(n) {
  return n === 0 ? false : isEven(n - 1);
}
print(isEven(100) + ' ' + isOdd(77) + ' ' + isEven(3));

// Ackermann on small arguments: deep non-tail recursion.
function ack(m, n) {
  if (m === 0) return n + 1;
  if (n === 0) return ack(m - 1, 1);
  return ack(m - 1, ack(m, n - 1));
}
print(ack(2, 3));

// Recursion depth of a few thousand frames.
function depth(n) {
  return n === 0 ? 0 : 1 + depth(n - 1);
}
print(depth(3000));

// A named function expression sees its own name; the name is read-only
// inside (assignment is silently ignored in sloppy code).
const fact = function f(n) {
  return n <= 1 ? 1 : n * f(n - 1);
};
print(fact(10));
const self = function g() {
  g = 0;
  return typeof g;
};
print(self());

// Counters: each call of the factory makes an independent closure.
function counter(start) {
  let n = start;
  return {
    inc() {
      return ++n;
    },
    get() {
      return n;
    },
  };
}
const c1 = counter(0);
const c2 = counter(100);
c1.inc();
c1.inc();
c2.inc();
print(c1.get() + ',' + c2.get());

// Closures over a shared variable see each other's writes.
function pair() {
  let v = 0;
  return { bump: () => ++v, read: () => v };
}
const br = pair();
const bump = br.bump;
const read = br.read;
bump();
bump();
bump();
print(read());

// Recursive closures over loop variables.
const fns = {};
for (let i = 0; i < 4; i++) {
  fns[i] = function rec(k) {
    return k === 0 ? i : rec(k - 1);
  };
}
print(fns[0](0) + ',' + fns[1](1) + ',' + fns[2](2) + ',' + fns[3](3));

// this: method call, detached call (strict), a method calling another.
// (Arrows capturing `this` are not supported yet; not tested here.)
const obj = {
  name: 'obj',
  plain() {
    return this === obj;
  },
  strictDetached() {
    'use strict';
    return this;
  },
  chain() {
    return this.plain() && this.name;
  },
};
const detached = obj.strictDetached;
print(obj.plain() + ',' + detached() + ',' + obj.chain());

// A recursive arrow through a const binding.
const sum = (n) => (n === 0 ? 0 : n + sum(n - 1));
print(sum(500));

// Exceptions unwind through many recursive frames.
function thrower(n) {
  if (n === 0) throw new RangeError('bottom');
  return thrower(n - 1) + 1;
}
try {
  thrower(200);
} catch (e) {
  print(e.name + ' ' + (e instanceof RangeError));
}

// Recursion that catches at each level.
function catcher(n) {
  if (n === 0) throw 0;
  try {
    return catcher(n - 1);
  } catch (e) {
    if (e < 5) throw e + 1;
    return 'caught at ' + n + ' with ' + e;
  }
}
print(catcher(10));
