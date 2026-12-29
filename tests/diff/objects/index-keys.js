// Array index keys versus ordinary property keys.
var a = [];
a[4294967294] = "last";
print(a.length);
a[4294967295] = "not-index";
print(a.length);
print(a[4294967295]);
var b = [];
b["01"] = 1; b["1.0"] = 2; b["-0"] = 3; b[-0] = 4; b["+1"] = 5;
print(b.length + "|" + b[0] + "|" + b["01"] + "|" + b["1.0"] + "|" + b["-0"] + "|" + b["+1"]);
var c = [];
c[1.5] = "f"; c[2.0] = "two"; c["2"] = "again";
print(c.length + "|" + c[1.5] + "|" + c["1.5"] + "|" + c[2]);
var d = []; d[" 3"] = 1; d["3 "] = 2; print(d.length);
var o = {};
o[1] = "a"; o["1"] = "b"; o[1.0] = "c"; o[-0] = "z";
print(Object.keys(o).join(",") + "|" + o[1] + "|" + o["0"]);
var o2 = { b: 1, 10: 1, a: 1, 2: 1, "-1": 1, 4294967295: 1, 4294967294: 1, "007": 1, 1.5: 1 };
print(Object.keys(o2).join(","));
print(Object.getOwnPropertyNames([5, 6]).join(","));
var e = [1, 2, 3];
e.length = 5; print(e.length + "|" + (3 in e) + "|" + e.join("-"));
e.length = "2"; print(e.length + "|" + e.join("-"));
try { e.length = -1; } catch (err) { print(err.name); }
try { e.length = 1.5; } catch (err) { print(err.name); }
try { new Array(-1); } catch (err) { print(err.name); }
try { new Array(4294967296); } catch (err) { print(err.name); }
print(new Array(3).length + "|" + new Array("3").length + "|" + new Array(1, 2).length);
var f = [1, 2, 3];
Object.defineProperty(f, "length", { writable: false });
try { "use strict"; f.push(4); } catch (err) { print(err.name); }
print(f.length + "|" + f[3]);
f[5] = 9; print(f.length + "|" + f[5]);
var g = [1, 2, 3];
Object.defineProperty(g, 1, { configurable: false });
g.length = 0;
print(g.length + "|" + g[0] + "|" + g[1]);
(function () { "use strict"; var h = [1, 2, 3]; Object.defineProperty(h, 1, { configurable: false }); try { h.length = 0; } catch (err) { print(err.name + h.length); } })();
var s = "hey";
print(s[0] + s["1"] + s[-1] + s[3] + s["01"] + s.length);
print(Object.keys("ab").join(",") + "|" + (1 in Object("ab")) + "|" + ("1" in Object("ab")));
var arrLike = { length: 2, 0: "x", 1: "y", 2: "z" };
print(Array.prototype.join.call(arrLike, "+"));
print(Array.prototype.indexOf.call({ length: 3, 2: NaN, 1: 0 }, -0));
var big = [];
big[100] = 1;
var count = 0; big.forEach(function () { count++; }); print(count);
print([, 1].indexOf(undefined) + "|" + [, 1].includes(undefined));
