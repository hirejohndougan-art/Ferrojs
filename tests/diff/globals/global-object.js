// The global object and global bindings (ECMA-262 9.1.1.4, 9.4): which
// declarations become properties of globalThis, the attributes of the
// built-in globals, implicit globals in sloppy code, and the global `this`.
//
// Note: Node runs this file in a vm context, whose global object reports
// `var` properties as configurable. The spec makes them non-configurable,
// so this file does not print the `configurable` attribute of a `var`.
function t(name, f) {
  try {
    print(name + ": " + f());
  } catch (e) {
    print(name + " threw " + e.name);
  }
}
function attrs(obj, key) {
  var d = Object.getOwnPropertyDescriptor(obj, key);
  if (d === undefined) return "absent";
  return ("value" in d ? "data" : "accessor") + " w=" + d.writable + " e=" + d.enumerable + " c=" + d.configurable;
}

// The global object itself.
t("typeof globalThis", () => typeof globalThis);
t("global this", () => this === globalThis);
t("globalThis attrs", () => attrs(globalThis, "globalThis"));
t("globalThis.globalThis", () => globalThis.globalThis === globalThis);
t("inherits Object.prototype", () => Object.prototype.isPrototypeOf(globalThis));
t("toString tag via Object", () => typeof Object.prototype.toString.call(globalThis));

// var and function declarations create properties; let, const and class do not.
var topVar = 1;
let topLet = 2;
const topConst = 3;
class TopClass {}
function topFn() { return 4; }
t("var is a property", () => globalThis.topVar + " " + ("topVar" in globalThis));
t("var enumerable/writable", () => { var d = Object.getOwnPropertyDescriptor(globalThis, "topVar"); return d.enumerable + " " + d.writable; });
t("let is not a property", () => ("topLet" in globalThis) + " " + topLet);
t("const is not a property", () => ("topConst" in globalThis) + " " + topConst);
t("class is not a property", () => ("TopClass" in globalThis) + " " + typeof TopClass);
t("function is a property", () => typeof globalThis.topFn + " " + globalThis.topFn());
t("delete var fails", () => (delete globalThis.topVar) + " " + topVar);
t("write through property", () => { globalThis.topVar = 10; return topVar; });
t("write through binding", () => { topVar = 11; return globalThis.topVar; });
var topVar;
t("redeclared var keeps value", () => topVar);
t("hoisted var before init", () => typeof hoistedLater + " " + ("hoistedLater" in globalThis));
var hoistedLater = "now";

// Implicit globals in sloppy code.
t("implicit global", () => { implicitOne = 5; return globalThis.implicitOne + " " + attrs(globalThis, "implicitOne"); });
t("delete implicit global", () => (delete globalThis.implicitOne) + " " + typeof implicitOne);
t("implicit global from nested fn", () => { (function () { (function () { deepImplicit = "deep"; })(); })(); return deepImplicit; });
t("strict implicit global", () => { "use strict"; strictImplicit = 1; return "no throw"; });
t("strict fn implicit global", () => (function () { "use strict"; strictImplicit2 = 1; return "no throw"; })());
t("not created after strict throw", () => typeof strictImplicit);

// Unresolvable references.
t("typeof undeclared", () => typeof neverDeclared);
t("read undeclared", () => neverDeclared);
t("call undeclared", () => neverDeclaredFn());
t("member of undeclared", () => neverDeclared.x);
t("typeof in TDZ", () => { typeof laterLet; let laterLet = 1; return "no throw"; });

// Properties added to globalThis are visible as bindings.
t("property becomes binding", () => { globalThis.viaProperty = 7; return viaProperty; });
t("defineProperty binding", () => { Object.defineProperty(globalThis, "fixedGlobal", { value: 8, writable: false, configurable: true }); return fixedGlobal; });
t("sloppy write to read-only", () => { fixedGlobal = 9; return fixedGlobal; });
t("strict write to read-only", () => { "use strict"; fixedGlobal = 9; return fixedGlobal; });
t("getter global", () => { var n = 0; Object.defineProperty(globalThis, "counter", { get: function () { return ++n; }, configurable: true }); return counter + counter + counter; });
t("setter global", () => { var seen = []; Object.defineProperty(globalThis, "sink", { set: function (v) { seen.push(v); }, configurable: true }); sink = 1; sink = "two"; return seen.join(","); });
t("delete then unresolvable", () => { globalThis.gone = 1; delete globalThis.gone; return typeof gone; });
t("in operator", () => ("Math" in globalThis) + " " + ("nope" in globalThis));

// Value properties of the global object (19.1) are read-only.
t("undefined attrs", () => attrs(globalThis, "undefined"));
t("NaN attrs", () => attrs(globalThis, "NaN"));
t("Infinity attrs", () => attrs(globalThis, "Infinity"));
t("sloppy assign undefined", () => { undefined = 1; return typeof undefined; });
t("strict assign undefined", () => { "use strict"; undefined = 1; return "no throw"; });
t("strict assign NaN", () => { "use strict"; NaN = 1; return "no throw"; });
t("strict assign Infinity", () => { "use strict"; Infinity = 1; return "no throw"; });
t("delete NaN", () => (delete globalThis.NaN) + " " + (NaN !== NaN));
t("local undefined shadow", () => { var undefined = 3; return undefined; });

// Function and constructor properties are writable, configurable, not enumerable.
var builtins = ["Object", "Array", "String", "Number", "Boolean", "Symbol",
  "Error", "TypeError", "RangeError", "ReferenceError", "SyntaxError", "EvalError", "URIError",
  "Math", "JSON",
  "Promise", "parseInt", "parseFloat", "isNaN", "isFinite"];
for (var i = 0; i < builtins.length; i++) {
  t(builtins[i] + " attrs", () => attrs(globalThis, builtins[i]));
}
t("enumerable own globals", () => {
  var keys = Object.keys(globalThis);
  var out = [];
  for (var j = 0; j < keys.length; j++) {
    var k = keys[j];
    if (builtins.indexOf(k) >= 0 || k === "undefined" || k === "NaN" || k === "Infinity" || k === "globalThis") out.push(k);
  }
  return out.length;
});
t("parseInt and isNaN", () => parseInt("12px") + " " + parseFloat("3.5e1x") + " " + isNaN("x") + " " + isFinite("1"));
t("global parseInt is Number.parseInt", () => parseInt === Number.parseInt && parseFloat === Number.parseFloat);
t("global isNaN is not Number.isNaN", () => isNaN !== Number.isNaN);

// Shadowing a global in a function leaves the global alone.
t("shadow Object locally", () => { var Object = 1; return typeof globalThis.Object; });
t("replace and restore global", () => {
  var saved = globalThis.parseInt;
  globalThis.parseInt = function () { return "patched"; };
  var r = parseInt("5");
  globalThis.parseInt = saved;
  return r + " " + parseInt("5");
});

// `this` in functions called without a receiver.
var obj = { m: function () { return this === globalThis; } };
var detached = obj.m;
t("sloppy fn this", () => (function () { return this === globalThis; })());
t("strict fn this", () => (function () { "use strict"; return this; })());
t("detached method this", () => detached());
t("arrow this at top level", () => (() => this === globalThis)());
t("call with null this sloppy", () => (function () { return this === globalThis; }).call(null));
t("call with null this strict", () => (function () { "use strict"; return this; }).call(null));
t("call with primitive this sloppy", () => typeof (function () { return this; }).call(5));
t("call with primitive this strict", () => typeof (function () { "use strict"; return this; }).call(5));

// Identifier lookup walks the global object's prototype chain
// (HasProperty, §9.1.1.2.1), and accessors on the global object run with
// the global object as `this`.
// (Node's vm global object answers inherited built-ins from the outer
// realm, so their identity is not compared here.)
t("inherited method binding", () => typeof hasOwnProperty + " " + typeof isPrototypeOf);
// Called without a receiver: `this` is undefined, so ToObject throws.
t("inherited method call", () => hasOwnProperty("Math"));
t("inherited added to Object.prototype", () => { Object.prototype.fromProto = "proto"; var r = fromProto + " " + typeof fromProto; delete Object.prototype.fromProto; return r; });
t("removed from Object.prototype", () => typeof fromProto);
t("strict assign inherited creates own", () => {
  "use strict";
  Object.prototype.inheritedW = 1;
  inheritedW = 2;
  var r = Object.prototype.inheritedW + " " + globalThis.hasOwnProperty("inheritedW") + " " + inheritedW;
  delete Object.prototype.inheritedW;
  delete globalThis.inheritedW;
  return r;
});
t("assign inherited read-only sloppy", () => {
  Object.defineProperty(Object.prototype, "inheritedRO", { value: 1, writable: false, configurable: true });
  inheritedRO = 2;
  var r = inheritedRO + " " + globalThis.hasOwnProperty("inheritedRO");
  delete Object.prototype.inheritedRO;
  return r;
});
t("assign inherited read-only strict", () => {
  "use strict";
  Object.defineProperty(Object.prototype, "inheritedRO2", { value: 1, writable: false, configurable: true });
  try {
    inheritedRO2 = 2;
    return "no throw";
  } finally {
    delete Object.prototype.inheritedRO2;
  }
});
t("inherited setter", () => {
  var log = [];
  Object.defineProperty(Object.prototype, "protoSink", { set: function (v) { log.push(v + ":" + (this === globalThis)); }, configurable: true });
  protoSink = "a";
  // (Node's vm global object also records an own property here; the
  // spec does not, so that is not printed.)
  delete Object.prototype.protoSink;
  return log.join(",");
});
// (A getter's `this` is the global object per the spec, but Node's vm
// global object passes its inner object instead, so it is not printed.)
t("getter that throws", () => {
  Object.defineProperty(globalThis, "boom", { get: function () { throw new RangeError("x"); }, configurable: true });
  try { return boom; } catch (e) { return "caught " + e.name; }
});
t("typeof calls getter", () => {
  var calls = 0;
  Object.defineProperty(globalThis, "typed", { get: function () { calls++; return 1; }, configurable: true });
  return typeof typed + " " + calls;
});
t("getter without setter sloppy", () => { Object.defineProperty(globalThis, "getOnly", { get: function () { return 1; }, configurable: true }); getOnly = 2; return getOnly; });
// (Strict assignment to it throws a TypeError per the spec; Node's vm
// global object ignores it, so that case is in the Rust tests instead.)
t("setter without getter", () => { Object.defineProperty(globalThis, "setOnly", { set: function (v) {}, configurable: true }); setOnly = 1; return typeof setOnly + " " + ("setOnly" in globalThis); });
t("strict setter global", () => { "use strict"; var got; Object.defineProperty(globalThis, "strictSink", { set: function (v) { got = v; }, configurable: true }); strictSink = 3; return got; });
t("compound assign accessor", () => {
  var store = 10;
  Object.defineProperty(globalThis, "acc", { get: function () { return store; }, set: function (v) { store = v; }, configurable: true });
  acc += 5;
  acc++;
  return store + " " + acc;
});
t("getter deletes itself", () => {
  Object.defineProperty(globalThis, "once", { get: function () { delete globalThis.once; return "first"; }, configurable: true });
  var a = once;
  return a + " " + typeof once;
});
t("getter called from nested function", () => {
  Object.defineProperty(globalThis, "nestedGet", { get: function () { return "n"; }, configurable: true });
  return (function () { return (function () { return nestedGet; })(); })();
});
