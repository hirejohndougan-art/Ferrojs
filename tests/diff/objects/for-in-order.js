// for-in order (EnumerateObjectProperties, ForIn/OfHeadEvaluation): own
// keys in OrdinaryOwnPropertyKeys order (indices ascending, then strings in
// creation order, symbols never), then each prototype's keys, skipping keys
// already seen. Object.keys order is checked in enumeration-order.js.

function forInKeys(o) {
  const out = [];
  for (const k in o) out.push(k);
  return out.join();
}

const mixed = {};
mixed.z = 1;
mixed[10] = 1;
mixed.a = 1;
mixed[2] = 1;
mixed['1'] = 1;
mixed[0] = 1;
print(forInKeys(mixed));

// Symbols and non-enumerable keys are skipped.
const s1 = Symbol('s1');
const withSyms = { b: 1, 5: 1, [s1]: 1, a: 1 };
print(forInKeys(withSyms));
const hidden = { a: 1 };
Object.defineProperty(hidden, 'h', { value: 1, enumerable: false });
hidden.b = 1;
print(forInKeys(hidden));

// Own keys first, then the prototype's, skipping keys already seen.
const base = { p: 1, shared: 1, 0: 1 };
const derived = Object.create(base);
derived.own = 1;
derived[1] = 1;
derived.shared = 2;
print(forInKeys(derived));

// A non-enumerable own key still hides the prototype's enumerable one.
const shadowHidden = Object.create({ x: 1, y: 1 });
Object.defineProperty(shadowHidden, 'x', { value: 1, enumerable: false });
print(forInKeys(shadowHidden));

// Arrays: indices ascending (holes skipped), then other keys; length is
// not enumerable.
const arr = [];
arr[3] = 'd';
arr.extra = 'x';
arr[0] = 'a';
arr[1] = 'b';
print(forInKeys(arr));

// String wrappers list their indices first; primitives are boxed.
const str = new String('hi');
str.extra = 1;
print(forInKeys(str));
print(forInKeys('abc'));

// null and undefined run the body zero times.
let count = 0;
for (const k in null) count++;
for (const k in undefined) count++;
print(count);

// Class prototype methods are not enumerable; instance fields are.
class D { f = 1; m() {} get g() { return 1; } }
print(forInKeys(new D()));

// Deleting a key not yet visited skips it.
const live = { a: 1, b: 2, c: 3 };
const visited = [];
for (const k in live) {
  visited.push(k);
  if (k === 'a') delete live.b;
}
print(visited.join());

// The keys are strings, also for array indices.
for (const k in [7]) print(typeof k);

// var, let and plain assignment targets; break and continue.
var last;
for (last in { a: 1, b: 2 });
print(last);
const target = {};
for (target.key in { p: 1, q: 2 });
print(target.key);
const seen = [];
for (let k in { a: 1, b: 2, c: 3, d: 4 }) {
  if (k === 'b') continue;
  if (k === 'd') break;
  seen.push(k);
}
print(seen.join());

// Closures capture a fresh binding per iteration with let/const.
const fns = [];
for (const k in { x: 1, y: 2 }) fns.push(() => k);
print(fns.map(f => f()).join());

// The object expression is evaluated once.
let evaluated = 0;
for (const k in (evaluated++, { a: 1, b: 2 }));
print(evaluated);
