// ArraySpeciesCreate (ECMA-262 10.4.2.3) and the Array.prototype methods
// that make their result through it: concat, filter, map, slice and
// splice. Which constructor is used, the length each method asks for,
// the order of the `constructor` and @@species reads, the errors, and
// how the results are filled (CreateDataPropertyOrThrow, plus the final
// `length` Set of slice, splice and concat).
function t(name, f) {
  try {
    print(name + ": " + f());
  } catch (e) {
    print(name + " threw " + e.name);
  }
}
function show(r) {
  if (Array.isArray(r)) return "array[" + r.length + "] " + r.join();
  var keys = Object.keys(r);
  return "object {" + keys.map(function (k) { return k + ":" + r[k]; }).join(",") + "}";
}
// A plain-object result maker that records the length it was asked for.
function maker(log) {
  return function (n) {
    log.push("new " + n);
    this.tag = "made";
  };
}
function withSpecies(a, S) {
  a.constructor = {};
  a.constructor[Symbol.species] = S;
  return a;
}

// The well-known symbol and Array's own @@species getter.
t("typeof Symbol.species", () => typeof Symbol.species);
t("Symbol.species description", () => Symbol.species.description);
t("Array[@@species] is Array", () => Array[Symbol.species] === Array);
t("@@species is an accessor", () => {
  var d = Object.getOwnPropertyDescriptor(Array, Symbol.species);
  return typeof d.get + " " + d.set + " " + d.enumerable + " " + d.configurable;
});
t("@@species getter returns this", () => {
  var get = Object.getOwnPropertyDescriptor(Array, Symbol.species).get;
  var o = {};
  return (get.call(o) === o) + " " + get.call(7);
});
t("@@species getter name", () => Object.getOwnPropertyDescriptor(Array, Symbol.species).get.name);

// Plain arrays: the default path gives an ordinary Array.
t("map default", () => show([1, 2, 3].map(function (x) { return x * 2; })));
t("filter default", () => show([1, 2, 3].filter(function (x) { return x & 1; })));
t("slice default", () => show([1, 2, 3].slice(1)));
t("splice default", () => show([1, 2, 3].splice(0, 2)));
t("concat default", () => show([1].concat([2, 3], 4)));

// Subclasses inherit Array's @@species, so results keep the subclass.
class Sub extends Array {}
t("subclass map", () => { var r = Sub.of(1, 2).map(function (x) { return x + 1; }); return (r instanceof Sub) + " " + show(r); });
t("subclass filter", () => { var r = Sub.of(1, 2, 3).filter(function (x) { return x > 1; }); return (r instanceof Sub) + " " + show(r); });
t("subclass slice", () => { var r = Sub.of(1, 2, 3).slice(); return (r instanceof Sub) + " " + show(r); });
t("subclass splice", () => { var r = Sub.of(1, 2, 3).splice(1); return (r instanceof Sub) + " " + show(r); });
t("subclass concat", () => { var r = Sub.of(1).concat([2]); return (r instanceof Sub) + " " + show(r); });
t("subclass result constructor", () => Sub.of(1).map(function (x) { return x; }).constructor === Sub);

// A subclass can redirect @@species.
class ToArray extends Array {
  static get [Symbol.species]() { return Array; }
}
t("species Array from subclass", () => { var r = ToArray.of(1, 2).map(function (x) { return x; }); return (r instanceof ToArray) + " " + Array.isArray(r) + " " + show(r); });
class ToUndef extends Array {
  static get [Symbol.species]() { return undefined; }
}
t("species undefined from subclass", () => { var r = ToUndef.of(1).slice(); return (r instanceof ToUndef) + " " + (r.constructor === Array); });
class ToNull extends Array {
  static get [Symbol.species]() { return null; }
}
t("species null from subclass", () => { var r = ToNull.of(1).filter(function () { return true; }); return (r instanceof ToNull) + " " + (r.constructor === Array); });
class Other extends Array {}
class ToOther extends Array {
  static get [Symbol.species]() { return Other; }
}
t("species another subclass", () => { var r = ToOther.of(5).concat(6); return (r instanceof Other) + " " + (r instanceof ToOther) + " " + show(r); });

// The constructor property decides: undefined means Array.
t("constructor undefined", () => { var a = [1, 2]; a.constructor = undefined; var r = a.map(function (x) { return x; }); return (r.constructor === Array) + " " + show(r); });
t("constructor deleted from proto chain", () => { var a = [1]; Object.setPrototypeOf(a, null); var r = Array.prototype.slice.call(a); return (Object.getPrototypeOf(r) === Array.prototype) + " " + show(r); });
// Not an object and not undefined: TypeError.
t("constructor number", () => { var a = [1]; a.constructor = 1; return a.slice(); });
t("constructor string", () => { var a = [1]; a.constructor = "Array"; return a.map(function (x) { return x; }); });
t("constructor null", () => { var a = [1]; a.constructor = null; return a.filter(function () { return true; }); });
t("constructor true", () => { var a = [1]; a.constructor = true; return a.concat(); });
t("constructor symbol", () => { var a = [1]; a.constructor = Symbol(); return a.splice(0); });
// An object whose @@species is undefined or null: Array.
t("species undefined", () => show(withSpecies([1, 2], undefined).slice()));
t("species null", () => show(withSpecies([1, 2], null).map(function (x) { return -x; })));
t("species missing", () => { var a = [3]; a.constructor = {}; return show(a.concat(4)); });
// A function constructor with no @@species of its own reaches
// Function.prototype, which has none: Array.
t("constructor a plain function", () => { var a = [1]; a.constructor = function F() {}; var r = a.slice(); return (r.constructor === Array) + " " + show(r); });
// @@species that is not a constructor: TypeError.
t("species number", () => withSpecies([1], 1).slice());
t("species object", () => withSpecies([1], {}).map(function (x) { return x; }));
t("species arrow", () => withSpecies([1], () => []).filter(function () { return true; }));
t("species method", () => withSpecies([1], { m() {} }.m).concat());
t("species generator", () => withSpecies([1], function* () {}).splice(0));
t("species async", () => withSpecies([1], async function () {}).slice());
t("species string", () => withSpecies([1], "Array").slice());

// The length each method asks for.
t("map asks for len", () => { var log = []; withSpecies([1, 2, 3], maker(log)).map(function (x) { return x; }); return log.join(); });
t("filter asks for 0", () => { var log = []; withSpecies([1, 2, 3], maker(log)).filter(function () { return true; }); return log.join(); });
t("slice asks for count", () => { var log = []; withSpecies([1, 2, 3, 4], maker(log)).slice(1, 3); return log.join(); });
t("slice empty count", () => { var log = []; withSpecies([1, 2], maker(log)).slice(2, 1); return log.join(); });
t("splice asks for deleteCount", () => { var log = []; withSpecies([1, 2, 3, 4], maker(log)).splice(1, 2); return log.join(); });
t("splice no args asks for 0", () => { var log = []; withSpecies([1, 2], maker(log)).splice(); return log.join(); });
t("splice start only", () => { var log = []; withSpecies([1, 2, 3], maker(log)).splice(1); return log.join(); });
t("concat asks for 0", () => { var log = []; withSpecies([1], maker(log)).concat([2, 3]); return log.join(); });
t("map empty asks for 0", () => { var log = []; withSpecies([], maker(log)).map(function (x) { return x; }); return log.join(); });

// How the results are filled.
t("map fills by index, no length", () => { var log = []; return show(withSpecies([1, 2], maker(log)).map(function (x) { return x * 10; })); });
t("map skips holes", () => { var log = []; return show(withSpecies([1, , 3], maker(log)).map(function (x) { return x; })); });
t("filter fills compactly", () => { var log = []; return show(withSpecies([1, 2, 3, 4], maker(log)).filter(function (x) { return x % 2 == 0; })); });
t("slice fills and sets length", () => { var log = []; return show(withSpecies([1, 2, 3], maker(log)).slice(1)); });
t("slice skips holes, length still set", () => { var log = []; return show(withSpecies([1, , 3], maker(log)).slice()); });
t("splice fills and sets length", () => { var log = []; var a = withSpecies([1, 2, 3, 4], maker(log)); var r = a.splice(1, 2, "x"); return show(r) + " / " + a.join(); });
t("concat fills and sets length", () => { var log = []; return show(withSpecies([1], maker(log)).concat([2, 3], 4)); });
t("concat with holes sets full length", () => { var log = []; return show(withSpecies([1, , 3], maker(log)).concat([, 5])); });

// The species constructor's result is used as is, even an array of a
// different length: elements overwrite, length follows the method's rules.
t("species returns a long array (map)", () => withSpecies([1, 2], function () { return [9, 9, 9, 9]; }).map(function (x) { return x; }).join());
t("species returns a long array (slice)", () => withSpecies([1, 2], function () { return [9, 9, 9, 9]; }).slice().join());
t("species returns a long array (filter)", () => withSpecies([1, 2], function () { return [9, 9, 9, 9]; }).filter(function () { return true; }).join());
t("species returns a long array (concat)", () => withSpecies([1], function () { return [9, 9, 9]; }).concat(2).join());
t("species returns a long array (splice)", () => withSpecies([1, 2, 3], function () { return [9, 9, 9, 9]; }).splice(0, 1).join());
t("species returns the receiver", () => {
  var a = [1, 2, 3];
  withSpecies(a, function () { return a; });
  var r = a.map(function (x) { return x * 2; });
  return (r === a) + " " + a.join();
});
t("species returns a shared target", () => {
  var target = [];
  var a = withSpecies([1, 2], function () { return target; });
  a.slice();
  a.map(function (x) { return x + 10; });
  return target.join() + " len " + target.length;
});

// CreateDataPropertyOrThrow fails on a result that won't take the key.
t("frozen result (map)", () => withSpecies([1], function () { return Object.freeze({}); }).map(function (x) { return x; }));
t("frozen result (filter, no match)", () => show(withSpecies([1], function () { return Object.freeze({}); }).filter(function () { return false; })));
t("frozen result (slice)", () => withSpecies([1], function () { return Object.freeze({}); }).slice());
t("frozen result (concat)", () => withSpecies([1], function () { return Object.freeze({}); }).concat());
t("frozen result (splice)", () => withSpecies([1], function () { return Object.freeze({}); }).splice(0));
t("non-extensible result", () => withSpecies([1], function () { return Object.preventExtensions({}); }).map(function (x) { return x; }));
t("non-writable index is redefined", () => {
  var r = withSpecies([1], function () { var o = {}; Object.defineProperty(o, "0", { value: 0, writable: false, configurable: true }); return o; }).map(function (x) { return x + 1; });
  var d = Object.getOwnPropertyDescriptor(r, "0");
  return d.value + " " + d.writable + " " + d.enumerable + " " + d.configurable;
});
t("non-configurable index", () => withSpecies([1], function () { var o = {}; Object.defineProperty(o, "0", { value: 0, writable: true, configurable: false }); return o; }).map(function (x) { return x; }));
// The length Set is an ordinary [[Set]]: a non-writable length throws.
t("slice length not writable", () => withSpecies([1], function () { var o = {}; Object.defineProperty(o, "length", { value: 0, writable: false }); return o; }).slice());
t("splice length not writable", () => withSpecies([1], function () { var o = {}; Object.defineProperty(o, "length", { value: 0, writable: false }); return o; }).splice(0));
t("concat length not writable", () => withSpecies([1], function () { var o = {}; Object.defineProperty(o, "length", { value: 0, writable: false }); return o; }).concat());
t("map length not writable is fine", () => show(withSpecies([1], function () { var o = {}; Object.defineProperty(o, "length", { value: 0, writable: false }); return o; }).map(function (x) { return x; })));
t("length setter is called", () => {
  var seen = [];
  withSpecies([1, 2], function () { return { set length(v) { seen.push(v); } }; }).slice();
  return seen.join();
});

// The reads happen in order, before any callback runs.
t("read order", () => {
  var log = [];
  var a = [1, 2];
  var C = {};
  Object.defineProperty(C, Symbol.species, { get: function () { log.push("species"); return undefined; } });
  Object.defineProperty(a, "constructor", { get: function () { log.push("constructor"); return C; } });
  a.map(function (x) { log.push("cb " + x); return x; });
  return log.join();
});
t("constructor getter throws", () => {
  var a = [1];
  Object.defineProperty(a, "constructor", { get: function () { throw new RangeError("c"); } });
  return a.slice();
});
t("species getter throws", () => {
  var a = [1];
  var C = {};
  Object.defineProperty(C, Symbol.species, { get: function () { throw new SyntaxError("s"); } });
  a.constructor = C;
  return a.filter(function () { return true; });
});
t("species constructor throws", () => withSpecies([1], function () { throw new EvalError("e"); }).concat());
t("callback not run when species fails", () => {
  var ran = false;
  try { withSpecies([1], 5).map(function () { ran = true; }); } catch (e) {}
  return ran;
});
t("map checks callback before species", () => {
  var log = [];
  var a = [1];
  Object.defineProperty(a, "constructor", { get: function () { log.push("constructor"); return undefined; } });
  try { a.map(5); } catch (e) { log.push(e.name); }
  return log.join();
});
t("filter checks callback before species", () => {
  var log = [];
  var a = [1];
  Object.defineProperty(a, "constructor", { get: function () { log.push("constructor"); return undefined; } });
  try { a.filter(null); } catch (e) { log.push(e.name); }
  return log.join();
});
t("slice reads length before constructor", () => {
  var log = [];
  var a = [1, 2, 3];
  Object.defineProperty(a, "constructor", { get: function () { log.push("constructor"); return undefined; } });
  a.slice({ valueOf: function () { log.push("start"); return 1; } }, { valueOf: function () { log.push("end"); return 2; } });
  return log.join();
});
t("splice converts arguments before constructor", () => {
  var log = [];
  var a = [1, 2, 3];
  Object.defineProperty(a, "constructor", { get: function () { log.push("constructor"); return undefined; } });
  a.splice({ valueOf: function () { log.push("start"); return 0; } }, { valueOf: function () { log.push("count"); return 1; } });
  return log.join() + " " + a.join();
});
t("species constructor gets new.target", () => {
  var nt;
  withSpecies([1], function F(n) { nt = new.target === F; }).slice();
  return nt;
});
t("species constructor gets one argument", () => {
  var count;
  withSpecies([1, 2], function () { count = arguments.length; }).map(function (x) { return x; });
  return count;
});
t("species class constructor", () => {
  class R { constructor(n) { this.asked = n; } }
  var r = withSpecies([7, 8], R).map(function (x) { return x; });
  return (r instanceof R) + " " + r.asked + " " + r[0] + r[1];
});

// Not an array: IsArray is false, so the result is a plain Array and the
// constructor property is never read.
t("array-like receiver map", () => {
  var read = false;
  var o = { length: 2, 0: "a", 1: "b" };
  Object.defineProperty(o, "constructor", { get: function () { read = true; return undefined; } });
  var r = Array.prototype.map.call(o, function (x) { return x.toUpperCase(); });
  return read + " " + Array.isArray(r) + " " + r.join();
});
t("array-like receiver slice", () => { var o = { length: 3, 0: 1, 2: 3, constructor: 5 }; var r = Array.prototype.slice.call(o); return Array.isArray(r) + " " + r.length + " " + (1 in r); });
t("array-like receiver splice", () => { var o = { length: 2, 0: 1, 1: 2, constructor: "x" }; var r = Array.prototype.splice.call(o, 0, 1); return Array.isArray(r) + " " + r.join() + " " + o.length; });
t("array-like receiver filter", () => Array.isArray(Array.prototype.filter.call({ length: 1, 0: 1, constructor: null }, function () { return true; })));
t("array-like receiver concat", () => { var r = Array.prototype.concat.call({ constructor: 1 }, 2); return Array.isArray(r) + " " + r.length; });
t("primitive receiver concat", () => { var r = Array.prototype.concat.call("ab", "c"); return Array.isArray(r) + " " + r.length + " " + typeof r[0]; });
t("arguments receiver", () => { var r = (function () { return Array.prototype.slice.call(arguments); })(1, 2); return Array.isArray(r) + " " + r.join(); });
