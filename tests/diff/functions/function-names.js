// NamedEvaluation (D-128): anonymous functions assigned to identifiers or
// used as parameter defaults are named after the binding.
var a;
a = function () {};
print(a.name);
a = () => {};
print(a.name);
a = (function () {});
print(a.name);
a = function own() {};
print(a.name);

g = function () {};
print(g.name);

function locals() {
  let r;
  r = () => {};
  let c;
  const getC = () => c;
  c = function () {};
  let s = 1;
  s = function () { return s; };
  return r.name + ',' + getC().name + ',' + s().name;
}
print(locals());

var l1 = 0;
l1 ||= function () {};
print(l1.name);
var l2 = 1;
l2 &&= () => {};
print(l2.name);
var l3 = null;
l3 ??= () => {};
print(l3.name);
function keep() {
  let k = function kk() {};
  let j = k;
  j ||= () => {};
  return '[' + j.name + ']';
}
print(keep());

// Not an IdentifierRef, or not an anonymous function definition.
var p;
(p) = function () {};
print('[' + p.name + ']');
var p2;
((p2)) ??= () => {};
print('[' + p2.name + ']');
var q;
q = (0, function () {});
print('[' + q.name + ']');
var b1, b2;
b1 = b2 = function () {};
print(b1.name + '|' + b2.name);
var o = {};
o.m = function () {};
print('[' + o.m.name + ']');

function defaults(x = function () {}, y = () => {}, z = function zz() {}) {
  return x.name + y.name + z.name;
}
print(defaults());
print(defaults(function given() {}));
function captured(w = () => {}) {
  return () => w.name;
}
print(captured()());
