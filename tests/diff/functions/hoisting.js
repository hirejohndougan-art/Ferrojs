// Hoisting and function-level scopes: var and function declarations,
// parameter scopes with defaults, named function expressions, arguments
// and closures that outlive their frame (side task,
// hold/side-bindings-corpus).

// Function declarations are hoisted with their body; a later declaration
// with the same name wins.
print(dup());
function dup() { return 'first'; }
function dup() { return 'second'; }
print(dup());

// var is hoisted as undefined; a var redeclaration without initializer
// keeps the current value.
print(typeof hv);
var hv = 1;
var hv;
print(hv);

// A var and a function of the same name: the function is the value until
// the var's initializer runs.
print(typeof both);
var both = 'var';
function both() {}
print(typeof both);

// Hoisting inside nested functions is per function.
function outerH() {
  var log = [typeof innerH, typeof v1];
  var v1 = 1;
  function innerH() { return typeof v1; }
  log.push(innerH());
  return log.join();
}
print(outerH());

// var inside blocks and loops belongs to the function.
function varInBlocks() {
  if (false) { var never = 1; }
  for (var a = 0; a < 2; a++) { var inLoop = a; }
  { var inBlock = 'b'; }
  return [typeof never, never, a, inLoop, inBlock].join();
}
print(varInBlocks());

// Calling a function before its declaration in the same function, in
// strict code (no Annex B block-function semantics involved).
function strictHoist() {
  'use strict';
  return helper() + 1;
  function helper() { return 41; }
}
print(strictHoist());

// Parameter defaults: later defaults see earlier parameters, earlier
// defaults can't see later ones, and body vars are separate.
function pd(a, b = a * 2, c = a + b) { return [a, b, c].join(); }
print(pd(1));
print(pd(1, undefined, 0));
print(pd(1, null));
function pdTdz(a = b, b = 1) { return a; }
try { pdTdz(); } catch (e) { print('param tdz ' + e.name); }
print(pdTdz(5));
// Defaults are evaluated on every call, not once.
var made = 0;
function fresh(o = { n: ++made }) { return o.n; }
fresh(); fresh();
print(fresh() + ',' + made + ',' + fresh({ n: 'given' }) + ',' + made);
// A body var with a parameter's name starts with the parameter's value.
function varCopiesParam(x = 'given') { var x; return x; }
print(varCopiesParam());
// Defaults can call the function itself and refer to outer bindings.
var outerDefault = 'outer';
function useOuter(s = outerDefault) { return s; }
print(useOuter());
function selfRef(n, f = selfRef) { return n === 0 ? 'done' : f(n - 1); }
print(selfRef(3));
// length counts parameters before the first default or rest.
print([function (a, b) {}.length, function (a, b = 1, c) {}.length, function (...r) {}.length].join());

// Named function expressions: the name is visible only inside and is
// read-only there (silently in sloppy code, TypeError in strict code).
var nfe = function fact(n) { return n <= 1 ? 1 : n * fact(n - 1); };
print(nfe(6));
print(typeof fact);
var sloppyName = function nm() { nm = 1; return typeof nm; };
print(sloppyName());
var strictName = function nm2() { 'use strict'; try { nm2 = 1; } catch (e) { return e.name; } };
print(strictName());
// A parameter or local with the same name shadows the function's name.
var shadowName = function sn(sn) { return sn; };
print(shadowName('arg'));
var localName = function ln() { var ln = 'local'; return ln; };
print(localName());

// Arrow functions take this and arguments from the enclosing function.
function arrowArgs() { return (() => arguments.length + ':' + arguments[0])(); }
print(arrowArgs('a', 'b', 'c'));
var holder = { v: 'holder', get() { return [1].map(() => this.v)[0]; } };
print(holder.get());

// Closures outlive their frames and share bindings with each other.
function makePair() {
  var shared = 0;
  return { inc: () => ++shared, dec: () => --shared, read: () => shared };
}
var p1 = makePair(), p2 = makePair();
p1.inc(); p1.inc(); p1.dec(); p2.dec();
print(p1.read() + ',' + p2.read());
// A closure sees assignments made after it was created.
function laterAssign() { var x = 'early'; var f = () => x; x = 'late'; return f(); }
print(laterAssign());
// Deeply nested closures reach every level.
function lvl1(a) { return function lvl2(b) { return function lvl3(c) { return () => a + b + c; }; }; }
print(lvl1('x')('y')('z')());
// Each call gets fresh bindings.
var gens = [];
for (var g = 0; g < 3; g++) gens.push(((n) => () => n * 10)(g));
print(gens.map((f) => f()).join());
// Recursion through a closure binding.
var countdown = (function () {
  var out = [];
  function step(n) { if (n < 0) return out.join(''); out.push(n); return step(n - 1); }
  return step;
})();
print(countdown(4));

// Function declarations in sloppy functions with the same name as a
// parameter replace the parameter's value.
function paramFn(x) { function x() { return 'fn'; } return typeof x; }
print(paramFn(1));
// A var with no initializer doesn't overwrite the parameter.
function paramVar(x) { var x; return x; }
print(paramVar('kept'));

// Global var and function declarations become global object properties.
var globalVarProp = 'gv';
function globalFnProp() {}
print(typeof globalThis.globalVarProp + ' ' + typeof globalThis.globalFnProp);
// Top-level let and const do not.
let globalLet = 1;
const globalConst = 2;
print(typeof globalThis.globalLet + ' ' + typeof globalThis.globalConst);
// Assigning to an undeclared name in sloppy code creates a global.
(function () { implicitGlobal = 'ig'; })();
print(globalThis.implicitGlobal);
// ...and in strict code throws.
try { (function () { 'use strict'; strictUndeclared = 1; })(); } catch (e) { print('strict ' + e.name); }
