// Hoisting: var and function declarations, the temporal dead zone of
// let, const and class, and the order declarations are instantiated in.

function errName(f) {
  try {
    return "ok:" + String(f());
  } catch (e) {
    return e.name;
  }
}

// var is hoisted and starts as undefined.
function varBefore() {
  const before = typeof v;
  var v = 3;
  return before + " " + v;
}
print(varBefore());

// Function declarations are hoisted with their body.
function fnBefore() {
  const r = early();
  function early() { return "early"; }
  return r;
}
print(fnBefore());

// A later function declaration with the same name wins.
function twice() {
  return dup();
  function dup() { return 1; }
  function dup() { return 2; }
}
print(twice());

// var with the same name as a function does not reset it until assigned.
function varAndFunction() {
  const first = typeof both;
  var both = "now a string";
  function both() {}
  return first + " " + typeof both;
}
print(varAndFunction());

// A parameter and a var of the same name share one binding.
function paramVar(p) {
  var p;
  const a = p;
  var p = p + 1;
  return a + " " + p;
}
print(paramVar(10));

// A function declaration replaces a parameter of the same name.
function paramFunction(f) {
  return typeof f;
  function f() {}
}
print(paramFunction(1));

// var inside blocks and loops is function-scoped.
function blockVar() {
  if (false) { var never = 1; }
  for (var i = 0; i < 3; i++) {}
  { var inner = "inner"; }
  return String(never) + " " + i + " " + inner;
}
print(blockVar());

// let, const and class are in the TDZ until their declaration runs.
print(errName(() => { const r = typeof t; let t = 1; return r; }));
print(errName(() => { t2 = 1; let t2; return t2; }));
print(errName(() => { const r = c; const c = 1; return r; }));
print(errName(() => { new K(); class K {} }));
print(errName(() => { let x = x + 1; return x; }));
print(errName(() => { let ok; return String(ok); }));

// A closure created before the declaration sees the binding once it exists.
function tdzClosure() {
  const read = () => later;
  const before = errName(read);
  let later = "ready";
  return before + " " + read();
}
print(tdzClosure());

// Block-scoped declarations shadow outer ones from the start of the block.
function shadow() {
  let s = "outer";
  {
    const r = errName(() => s);
    let s = "inner";
    return r + " " + s;
  }
}
print(shadow());

// Strict code: a function declared in a block is scoped to that block.
function strictBlockFunction() {
  "use strict";
  {
    function inBlock() { return "in"; }
    var seen = inBlock();
  }
  return seen + " " + typeof inBlock;
}
print(strictBlockFunction());

// typeof on an undeclared name is not an error; reading one is.
print(typeof neverDeclaredAnywhere);
print(errName(() => neverDeclaredAnywhere));

// Each loop iteration gets a fresh let binding; var shares one.
function loopBindings() {
  const lets = [];
  const vars = [];
  for (let i = 0; i < 3; i++) lets.push(() => i);
  for (var j = 0; j < 3; j++) vars.push(() => j);
  return lets.map((f) => f()).join(",") + " " + vars.map((f) => f()).join(",");
}
print(loopBindings());

// A const declared in a loop body is fresh each iteration too.
function bodyBindings() {
  const fs = [];
  const keys = Object.keys({ a: 1, b: 2 });
  for (let n = 0; n < keys.length; n++) {
    const k = keys[n];
    fs.push(() => k + n);
  }
  let w = 0;
  while (w < 2) {
    const v = w * 10;
    fs.push(() => v);
    w++;
  }
  return fs.map((f) => f()).join(",");
}
print(bodyBindings());

// Default parameters run in their own scope, left to right.
function defaults(a = 1, b = a + 1, c = () => a + b) {
  return b + " " + c() + " " + a;
}
print(defaults() + " / " + defaults(5));
function defaultsVar(a = 1, b = a + 1) {
  var a = a * 100;
  return a + " " + b;
}
print(defaultsVar());
print(errName(() => (function (x = y, y = 1) { return x; })()));

// Named function expressions bind their own name, read-only.
const fe = function selfNamed() {
  selfNamed = 5;
  return typeof selfNamed;
};
print(fe());
const feStrict = function selfStrict() {
  "use strict";
  return errName(() => { selfStrict = 5; });
};
print(feStrict());
print(typeof selfNamed);

// Global var and function declarations become properties of globalThis.
var globalVar = 1;
function globalFn() {}
let globalLet = 2;
print(("globalVar" in globalThis) + " " + ("globalFn" in globalThis) + " " + ("globalLet" in globalThis));
print(typeof hoistedGlobal + " " + hoistedGlobal());
function hoistedGlobal() { return "hoisted"; }

// More strict block functions: usable before their line in the block,
// shadowing an outer function, capturing block bindings, recursive,
// in switch cases and in nested blocks.
function strictBlocks() {
  "use strict";
  const out = [];
  function f() { return "outer"; }
  {
    out.push(f());
    function f() { return "block"; }
    out.push(f());
  }
  out.push(f());
  {
    let count = 0;
    function bump() { count++; return count; }
    bump();
    out.push(bump() + count);
  }
  {
    function fact(n) { return n <= 1 ? 1 : n * fact(n - 1); }
    out.push(fact(5));
  }
  const fns = [];
  for (let i = 0; i < 3; i++) {
    function capture() { return i; }
    fns.push(capture);
  }
  out.push(fns.map((g) => g()).join(""));
  for (let k = 1; k <= 2; k++) {
    if (k > 0) {
      function nested() { return k * 2; }
      out.push(nested());
    }
  }
  return out.join(" ");
}
print(strictBlocks());

function strictSwitch(x) {
  "use strict";
  switch (x) {
    case 1:
      return early();
    case 2:
      function early() { return "early" + x; }
      return early();
    default:
      return typeof early;
  }
}
print(strictSwitch(1) + " " + strictSwitch(2) + " " + strictSwitch(3));

class WithBlocks {
  run() {
    {
      function helper() { return this; }
      return String(helper()) + " " + typeof helper;
    }
  }
}
print(new WithBlocks().run());
