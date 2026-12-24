// Hoisting, TDZ, closures, defaults, recursion, error kinds and
// accessors with compound assignment (side task, D-128).
print(typeof hoisted); function hoisted() { return 1; }
print(vv); var vv = 3; print(vv);
try { print(tdz); let tdz = 1; } catch (e) { print(e.name); }
try { typeof tdz2; let tdz2 = 1; } catch (e) { print(e.name); }
try { const c = 1; c = 2; } catch (e) { print(e.name); }
{ let sh = 'inner'; print(sh); } 
let sh = 'outer'; print(sh);
function counter() { let n = 0; return function () { return ++n; }; }
const c1 = counter(), c2 = counter(); c1(); c1(); print(c1() + ',' + c2());
var fs = {}; for (var i = 0; i < 3; i++) fs[i] = function () { return i; }; print(fs[0]() + '' + fs[2]());
var gs = {}; for (let j = 0; j < 3; j++) { gs[j] = () => j; j += 0; } print(gs[0]() + '' + gs[2]());
function shadow(x) { { let x = 2; } return x; } print(shadow(1));
function params(a, b = a + 1, c = b * 2) { return a + b + c; } print(params(1)); print(params(1, 5));
function rec(n) { return n <= 1 ? 1 : n * rec(n - 1); } print(rec(20)); print(rec(25));
const fact = function self(n) { return n ? n * self(n - 1) : 1; }; print(fact(5));
print((function () { return typeof self; })());
const arrow = (a) => (b) => a + b; print(arrow(2)(3));
let ac = 0; const inc = () => { ac++; }; inc(); inc(); print(ac);
function outerFn() { var x = 'o'; function innerFn() { return x; } x = 'changed'; return innerFn(); } print(outerFn());
try { undefinedFn(); } catch (e) { print(e instanceof ReferenceError); }
try { null.x; } catch (e) { print(e.name); }
try { (void 0).y = 1; } catch (e) { print(e.name); }
try { let q = 1; q(); } catch (e) { print(e.name); }
try { try { throw new Error('a'); } finally { print('fin'); } } catch (e) { print(e.name); }
try { throw new RangeError('r'); } catch (e) { print(e.name + ' ' + (e instanceof Error) + ' ' + (e instanceof RangeError)); }
const er = new TypeError('m'); print(er.message + '|' + er.name + '|' + String(er));
print(String(new Error('')));
print(String(new Error()));
function deep(n) { return n === 0 ? 0 : 1 + deep(n - 1); } print(deep(5000));
try { (function inf() { inf(); })(); } catch (e) { print(e.name); }
const ob = { get g() { return this._v * 2; }, set g(v) { this._v = v; }, _v: 1 };
ob.g = 5; print(ob.g); ob.g += 1; print(ob._v); ob.g++; print(ob._v);
print('g' in ob); print(1 in { 1: 'a' }); print('1' in { 1: 'a' });
const nested = { a: { b: { c: 'deep' } } }; print(nested.a.b.c); print(nested['a']['b'].c);
const keys = {}; keys[1.5] = 'x'; keys[-0] = 'z'; print(keys['1.5'] + keys['0']);
print(delete nested.a.b); print(typeof nested.a.b);
print(delete nested.nope);
