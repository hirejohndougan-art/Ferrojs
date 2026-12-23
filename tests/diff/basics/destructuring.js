// Destructuring and iteration (task 1.12c).
function show(...a) {
  let s = '';
  for (let i = 0; i < a.length; i++) s += (i ? ' ' : '') + String(a[i]);
  print(s);
}
let [a, b = 5, , ...r] = [1, undefined, 3, 4, 5];
show(a, b, r.length, r[0], r[1]);
var { x, y: { z = 9 } = {}, ...rest } = { x: 1, q: 2, w: 3 };
show(x, z, rest.q, rest.w, rest.x);
let p, q;
[p, q] = [q, p] = [7, 8];
show(p, q);
const o = {};
({ a: o.k, b: o['m'] = function () {} } = { a: 10 });
show(o.k, typeof o.m, o.m.name);
try {
  throw [1, 2];
} catch ([e1, e2]) {
  show(e1 + e2);
}
let closed = 0;
const it = {
  [Symbol.iterator]() {
    return {
      next() {
        return { value: undefined, done: false };
      },
      return() {
        closed++;
        return {};
      },
    };
  },
};
let [i1] = it;
show(i1, closed);
try {
  let [i2 = (() => { throw 1; })()] = it;
} catch (e) {
  show('caught', e, closed);
}
let { f = () => 1, g = function () {} } = {};
show(f.name, g.name);
function params([u, v], { w } = { w: 3 }, ...[last]) {
  return u + v + w + last;
}
show(params([1, 2], undefined, 4), params.length);
const ai = [1, 2].values();
show(ai.next().value, ai.next().value, ai.next().done);
show([...[1, 2].keys()].length, [...[7, 8].entries()][1][1]);
function args() {
  return [...arguments].length;
}
show(args(1, 2, 3));
