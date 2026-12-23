// Function.prototype.call, apply and bind (task 1.13b).
function f(a, b) {
  return this.x + a + b;
}
var o = { x: 1 };
print(f.call(o, 2, 3));
print(f.apply(o, { length: 2, 0: 2, 1: 3 }));
print(f.apply(o, { length: 2, 0: "a", 1: "b" }));
print(f.apply(o, null) + " " + f.apply(o));

var g = f.bind(o, 10);
print(g(5) + " " + g.length + " " + g.name + " " + typeof g);
print(g.prototype === undefined);
print(f.call.length + " " + f.apply.length + " " + f.bind.length + " " + f.toString.length);
print(f.call.name + " " + f.apply.name + " " + f.bind.name + " " + f.toString.name);

function P(a, b) {
  this.a = a;
  this.b = b;
}
var B = P.bind(null, 1);
var p = new B(2);
print(p.a + " " + p.b + " " + (p instanceof P) + " " + (p instanceof B));
var B2 = B.bind(null, 7);
var q = new B2();
print(q.a + " " + q.b + " " + (q instanceof B2));

print(f.call.call(f, o, 1, 1));
print(f.apply.call(f, o, { length: 2, 0: 1, 1: 2 }));
print(f.bind.call(f, o).call(null, 1, 2));

try {
  f.call.call(1);
} catch (e) {
  print(e.name);
}
try {
  f.apply(null, 1);
} catch (e) {
  print(e.name);
}
try {
  new f.call();
} catch (e) {
  print(e.name);
}
var arrow = () => 1;
try {
  new (arrow.bind(null))();
} catch (e) {
  print(e.name);
}
try {
  f.bind.call({});
} catch (e) {
  print(e.name);
}
try {
  f.toString.call({});
} catch (e) {
  print(e.name);
}

var deep = f;
for (var i = 0; i < 100; i++) deep = deep.bind(o);
print(deep(1, 2) + " " + deep.name.length);

var E = Error.bind(null, "msg");
var e = new E();
print(e.message + " " + (e instanceof Error) + " " + (e instanceof E));

function len3(a, b, c) {}
print(len3.bind(null, 1, 2, 3, 4).length + " " + len3.bind().length);
len3.name = "ignored";
print(len3.bind().name);

function rec(n) {
  return n === 0 ? "done" : rec.call(null, n - 1);
}
print(rec(1000));

function strictThis() {
  "use strict";
  return this;
}
print(strictThis.call(5) + " " + strictThis.call(undefined) + " " + strictThis.bind("s")());
print(String(strictThis.apply(null)));
