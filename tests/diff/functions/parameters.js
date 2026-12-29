// Parameter lists: defaults, their scope and evaluation order, rest
// parameters, destructuring patterns, `length`, and how parameters interact
// with `arguments` and with `var` declarations in the body.

var log = [];
function note(x) { log.push(x); return x; }

// Defaults are evaluated left to right, only for `undefined`, each call anew.
function order(a = note('a'), b = note('b'), c = note('c')) { return [a, b, c].join(); }
print(order());
print(order(1, undefined, 3));
print(order(null, 0, false));
print(log.join());

var made = 0;
function fresh(o = { n: ++made }) { return o.n; }
print([fresh(), fresh(), fresh({ n: 'given' }), made].join());

// A default may use earlier parameters, but not later ones (TDZ).
function earlier(a, b = a * 2, c = a + b) { return [a, b, c].join(); }
print(earlier(3));
print(earlier(3, 1));
function later(a = b, b = 1) { return a; }
try { later(); print('no error'); } catch (e) { print('later: ' + e.name); }
print(later(5));
function self(a = a) { return a; }
try { self(); print('no error'); } catch (e) { print('self: ' + e.name); }

// Defaults see the outer scope, not the body's declarations.
var x = 'outer';
function outerSeen(a = x) { var x = 'body'; return a + ' ' + x; }
print(outerSeen());
function bodyVarCopies(a = 1) { var a; return a; }
print(bodyVarCopies());
print(bodyVarCopies(7));
function closureWrites(a, set = (v) => { a = v; }) { set('changed'); return a; }
print(closureWrites('orig'));
function bodyFnHidden(f = () => typeof g) { function g() {} return f(); }
print(bodyFnHidden());

// Default expressions can call functions, throw, and use `this`/`arguments`.
function thrower() { throw new RangeError('no'); }
function throws(a = thrower()) { return 'no default needed'; }
try { throws(); } catch (e) { print('default threw ' + e.name); }
print(throws(1));
var holder = { v: 9, m(a = this.v) { return a; } };
print(holder.m());
print(holder.m(2));
function argsInDefault(a, b = arguments.length) { return b; }
print(argsInDefault(1));
print(argsInDefault(1, undefined, 3));

// `length` counts parameters before the first default or rest.
function l0(a = 1, b) {}
function l1(a, b = 1, c) {}
function l2(a, b, ...c) {}
function l3(a, [b, c], { d }) {}
print([l0.length, l1.length, l2.length, l3.length, ((...r) => 0).length, ((a, b = 2) => 0).length].join());

// Rest parameters are real arrays and collect only what is left.
function rest(a, ...more) { return [a, Array.isArray(more), more.length, more.join('|')].join(); }
print(rest());
print(rest(1));
print(rest(1, 2, 3));
function restPattern(...[first, second = 'd']) { return first + ',' + second; }
print(restPattern('x'));
print(restPattern('x', 'y'));

// Destructuring patterns in parameters, with defaults at both levels.
function pat({ a, b: { c } = { c: 'cd' }, ...others } = {}, [d, , e = 'ed'] = []) {
  return [a, c, Object.keys(others).join('+'), d, e].join();
}
print(pat());
print(pat({ a: 1, b: { c: 2 }, z: 3, y: 4 }, [5, 6, 7]));
print(pat({ a: 1 }, [5]));
try { pat(null); } catch (e) { print('null pattern ' + e.name); }
function patOrder({ a = note('pa') } = note({}), b = note('pb')) { return 'ok'; }
log = [];
patOrder();
print(log.length + ' ' + log[1] + ' ' + log[2]);

// Patterns read their source in order: getters, then iterators (closed early).
var src = {
  get first() { note('get first'); return 1; },
  get second() { note('get second'); return undefined; },
};
function getters({ second = note('second default'), first }) { return first; }
log = [];
getters(src);
print(log.join());
function iterable(values) {
  return {
    [Symbol.iterator]() {
      var i = 0;
      return {
        next() { note('next'); return { done: i >= values.length, value: values[i++] }; },
        return() { note('return'); return {}; },
      };
    },
  };
}
function takeTwo([a, b]) { return a + b; }
log = [];
print(takeTwo(iterable([1, 2, 3])) + ' ' + log.join());
log = [];
print(takeTwo(iterable([4])) + ' ' + log.join());
function takeRest([a, ...r]) { return a + ':' + r.join(); }
log = [];
print(takeRest(iterable([1, 2, 3])) + ' ' + log.join());
function throwInPattern([a = thrower()]) { return a; }
log = [];
try { throwInPattern(iterable([undefined, 2])); } catch (e) { print(e.name + ' ' + log.join()); }
try { takeTwo(5); } catch (e) { print('not iterable ' + e.name); }

// `arguments` is unmapped once the list has defaults, rest or patterns.
function mapped(a) { a = 2; return arguments[0]; }
function mappedBack(a) { arguments[0] = 3; return a; }
function unmapped(a = 0) { a = 2; return arguments[0]; }
function unmappedBack(a = 0) { arguments[0] = 3; return a; }
function unmappedRest(a, ...r) { a = 2; return arguments[0]; }
function unmappedPat(a, { b }) { a = 2; return arguments[0]; }
print([mapped(1), mappedBack(1), unmapped(1), unmappedBack(1), unmappedRest(1), unmappedPat(1, {})].join());
function defaultNotInArgs(a = 5) { return arguments.length + ' ' + arguments[0]; }
print(defaultNotInArgs());

// Duplicate names are allowed in simple sloppy lists; the last one wins.
function dup(a, a) { return a; }
print(dup(1, 2));
print(dup(1));

// Arrow functions: defaults, rest, patterns, lexical `this` in defaults.
var arrows = {
  v: 'obj',
  make() { return (a = this.v, ...r) => a + ':' + r.length; },
};
print(arrows.make()());
print(arrows.make()('given', 1, 2));
var swap = ([a, b]) => [b, a];
print(swap([1, 2]).join());
var nested = ({ p: [q = 'dq'] = [] } = {}) => q;
print(nested() + ' ' + nested({ p: ['got'] }));

// Generators and async functions evaluate defaults at call time.
log = [];
function* gen(a = note('gen default')) { note('gen body'); yield a; }
var it = gen();
print(log.join());
print(it.next().value + ' ' + log.join());
function* genThrows(a = thrower()) { yield 1; }
try { genThrows(); print('no error'); } catch (e) { print('generator default ' + e.name); }
var asyncResult = [];
async function asyncDefault(a = note('async default')) { return a; }
log = [];
asyncDefault().then((v) => asyncResult.push(v));
print(log.join());
async function asyncThrows(a = thrower()) { return 1; }
var rejected = false;
try { asyncThrows().catch((e) => { asyncResult.push('rejected ' + e.name); }); } catch (e) { rejected = true; }
print('async default threw synchronously: ' + rejected);

// Class constructors and methods take the same lists.
class Point {
  constructor(x = 0, y = x) { this.x = x; this.y = y; }
  moved({ dx = 0, dy = 0 } = {}) { return new Point(this.x + dx, this.y + dy); }
  static of(...xy) { return new Point(...xy); }
}
var p = new Point(2).moved({ dy: 5 });
print(p.x + ',' + p.y);
print(Point.of().x + ',' + Point.of(1, 2).y);
print(Point.length + ' ' + Point.prototype.moved.length + ' ' + Point.of.length);

// Defaults referring to the function itself and to outer bindings later changed.
var base = 1;
function late(a = base) { return a; }
base = 2;
print(late());
function recursiveDefault(n, acc = n <= 1 ? 1 : n * recursiveDefault(n - 1)) { return acc; }
print(recursiveDefault(5));

Promise.resolve().then(() => print('microtasks: ' + asyncResult.join()));
