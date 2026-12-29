// Setting and defining an array's length with values that are not numbers.
var log = [];
var a = [1, 2, 3, 4];
a.length = "2";
print(a.length + "|" + a.join("-"));
a.length = true; print(a.length + "|" + a.join("-"));
a.length = null; print(a.length);
a.length = "  0x3 "; print(a.length + "|" + a.join("-"));
a.length = [2]; print(a.length);
a.length = new Number(4); print(a.length);
a.length = new String("1"); print(a.length);
a.length = "-0"; print(a.length + "|" + Object.is(a.length, 0));
var calls = 0;
var obj = { valueOf: function () { calls++; return 2; } };
var b = [1, 2, 3];
b.length = obj;
print(b.length + "|" + calls);
calls = 0;
var c = [1, 2, 3];
Object.defineProperty(c, "length", { value: obj });
print(c.length + "|" + calls);
var order = [];
var both = { valueOf: function () { order.push("valueOf"); return 1; }, toString: function () { order.push("toString"); return "2"; } };
var d = [5, 6, 7];
d.length = both;
print(d.length + "|" + order.join(","));
order = [];
var strHint = { toString: function () { order.push("toString"); return "1"; }, valueOf: undefined };
var e = [5, 6];
e.length = strHint;
print(e.length + "|" + order.join(","));
var bad = [undefined, "1.5", "-1", "abc", "4294967296", "1e10", "Infinity", NaN, {}, [1, 2], "", " ", "0b11", "0o7", "1_0"];
for (var i = 0; i < bad.length; i++) {
  var arr = [1];
  try { arr.length = bad[i]; print(i + " ok " + arr.length); }
  catch (err) { print(i + " " + err.name + " " + arr.length); }
}
try { [1].length = Symbol("s"); } catch (err) { print(err.name); }
try { [1].length = { valueOf: function () { throw new SyntaxError("x"); } }; } catch (err) { print(err.name); }
try { [1].length = { valueOf: function () { return {}; }, toString: function () { return {}; } }; } catch (err) { print(err.name); }
try { Object.defineProperty([1], "length", { value: "x" }); } catch (err) { print(err.name); }
try { Object.defineProperty([1], "length", { value: -1, writable: true }); } catch (err) { print(err.name); }
var shrinkInside = [1, 2, 3, 4, 5];
shrinkInside.length = { valueOf: function () { shrinkInside.length = 1; return 3; } };
print(shrinkInside.length + "|" + shrinkInside.join("-"));
var growInside = [1, 2];
growInside.length = { valueOf: function () { growInside.push(9, 9, 9); return 3; } };
print(growInside.length + "|" + growInside.join("-"));
(function () {
  var fa = [1, 2, 3];
  var v = { valueOf: function () { Object.defineProperty(fa, "length", { writable: false }); return 1; } };
  try { fa.length = v; print("set " + fa.length); } catch (err) { print(err.name + " " + fa.length); }
})();
(function () {
  "use strict";
  var fa = [1, 2, 3];
  var v = { valueOf: function () { Object.defineProperty(fa, "length", { writable: false }); return 1; } };
  try { fa.length = v; print("set " + fa.length); } catch (err) { print(err.name + " " + fa.length); }
})();
(function () {
  "use strict";
  var fz = Object.freeze([1, 2]);
  var n = 0;
  try { fz.length = { valueOf: function () { n++; return 0; } }; } catch (err) { print(err.name + " " + n + " " + fz.length); }
})();
var nonWritable = [1, 2, 3];
Object.defineProperty(nonWritable, "length", { writable: false });
print(Object.defineProperty(nonWritable, "length", { value: "3" }) === nonWritable);
try { Object.defineProperty(nonWritable, "length", { value: "2" }); } catch (err) { print(err.name); }
var pinned = [1, 2, 3];
Object.defineProperty(pinned, 1, { value: 2, configurable: false });
pinned.length = "0";
print(pinned.length + "|" + pinned.join("-"));
var desc = Object.getOwnPropertyDescriptor(["a"], "length");
print(desc.value + "|" + desc.writable + "|" + desc.enumerable + "|" + desc.configurable);
