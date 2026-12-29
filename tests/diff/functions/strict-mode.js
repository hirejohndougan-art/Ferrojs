// Strict mode: silent failures in sloppy code become TypeErrors or
// ReferenceErrors in strict code; `this` is not boxed or replaced.

function name(f) {
  try {
    f();
    return "ok";
  } catch (e) {
    return e.name;
  }
}

// Assignment to an undeclared name.
print(name(function () { "use strict"; undeclaredStrict = 1; }));
print(name(function () { sloppyCreated = 1; }) + " " + typeof sloppyCreated);
print(typeof undeclaredStrict);

// Writes to a non-writable data property.
const frozen = Object.freeze({ a: 1 });
print(name(function () { frozen.a = 2; }) + " " + frozen.a);
print(name(function () { "use strict"; frozen.a = 2; }) + " " + frozen.a);
print(name(function () { "use strict"; frozen.b = 2; }) + " " + frozen.b);

const ro = {};
Object.defineProperty(ro, "x", { value: 1, writable: false, configurable: true });
print(name(function () { ro.x = 5; }) + " " + ro.x);
print(name(function () { "use strict"; ro.x = 5; }) + " " + ro.x);
print(name(function () { "use strict"; ro.x += 1; }) + " " + ro.x);
print(name(function () { "use strict"; ro.x++; }) + " " + ro.x);

// Inherited read-only properties also block the write.
const child = Object.create(ro);
print(name(function () { child.x = 9; }) + " " + child.x + " " + Object.keys(child).length);
print(name(function () { "use strict"; child.x = 9; }) + " " + child.x);

// Getter without a setter.
const getterOnly = { get g() { return 7; } };
print(name(function () { getterOnly.g = 1; }) + " " + getterOnly.g);
print(name(function () { "use strict"; getterOnly.g = 1; }) + " " + getterOnly.g);

// Non-extensible objects.
const sealed = Object.preventExtensions({ k: 1 });
print(name(function () { sealed.n = 1; }) + " " + ("n" in sealed));
print(name(function () { "use strict"; sealed.n = 1; }) + " " + ("n" in sealed));
print(name(function () { "use strict"; sealed.k = 2; }) + " " + sealed.k);

// delete of a non-configurable property.
const nc = {};
Object.defineProperty(nc, "p", { value: 1, configurable: false });
print(name(function () { return delete nc.p; }) + " " + (function () { return delete nc.p; })());
print(name(function () { "use strict"; delete nc.p; }) + " " + nc.p);
print((function () { "use strict"; const o = { q: 1 }; return delete o.q && !("q" in o); })());
print((function () { "use strict"; return delete nc.missing; })());

// Property writes on primitives.
print(name(function () { const s = "abc"; s.extra = 1; return s.extra; }));
print(name(function () { "use strict"; const s = "abc"; s.extra = 1; }));
print(name(function () { "use strict"; const n = 5; n.extra = 1; }));
print(name(function () { "use strict"; const s = "abc"; s.length = 1; }));
print(name(function () { "use strict"; const s = "abc"; s[0] = "z"; }));
print(name(function () { "use strict"; let u; u.x = 1; }));

// `this` in plain calls.
function sloppyThis() { return this; }
function strictThis() { "use strict"; return this; }
print((sloppyThis() === globalThis) + " " + String(strictThis()));
print(typeof sloppyThis.call(5) + " " + typeof strictThis.call(5));
print(typeof sloppyThis.call("s") + " " + typeof strictThis.call("s"));
print((sloppyThis.call(null) === globalThis) + " " + String(strictThis.call(null)));
print((sloppyThis.call(undefined) === globalThis) + " " + String(strictThis.call(undefined)));
print((sloppyThis.call(true) instanceof Boolean) + " " + strictThis.call(true));

// The directive must come first; a later string is just an expression.
function notDirective() { let x = 1; "use strict"; return this === globalThis; }
print(notDirective());
function afterOther() { "other"; "use strict"; return this; }
print(String(afterOther()));

// Strictness is inherited by nested functions and arrows.
function outerStrict() {
  "use strict";
  function inner() { return this; }
  const arrow = () => this;
  return String(inner()) + " " + String(arrow());
}
print(outerStrict());
print(String((function () { "use strict"; return (() => this)(); }).call(3)));

// Class bodies are always strict.
class Box {
  method() { return this; }
  static make() { undeclaredInClass = 1; }
}
const detached = new Box().method;
print(String(detached()));
print(name(() => Box.make()) + " " + typeof undeclaredInClass);

// Arrow functions take `this` from where they are written.
const holder = {
  v: 42,
  viaArrow() { return [1].map(() => this.v)[0]; },
  viaFunction() { "use strict"; return [1].map(function () { return this; })[0]; },
  withThisArg() { return [1].map(function () { return this.v; }, this)[0]; },
};
print(holder.viaArrow() + " " + String(holder.viaFunction()) + " " + holder.withThisArg());

// Strict functions: arguments is not linked to parameters.
function linked(a) { arguments[0] = 9; return a; }
function unlinked(a) { "use strict"; arguments[0] = 9; return a; }
print(linked(1) + " " + unlinked(1));
