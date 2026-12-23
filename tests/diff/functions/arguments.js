// The arguments object, mapped and unmapped, and lexical `this`
// (task 1.12d).

function count() { return arguments.length; }
print(count() + ' ' + count(1) + ' ' + count(1, 2, 3));

function sum() {
  var s = 0;
  for (var i = 0; i < arguments.length; i++) s += arguments[i];
  return s;
}
print(sum(1, 2, 3, 4));

// Mapped: the parameter and the element are one value.
function mapped(a, b) {
  arguments[0] = 'A';
  b = 'B';
  return a + arguments[1] + arguments.length;
}
print(mapped(1, 2, 3));

// Only parameters with an argument are mapped.
function partly(a, b) {
  b = 5;
  return String(arguments[1]) + ' ' + arguments.length;
}
print(partly(1));

// Delete ends the mapping; the parameter keeps its last value.
function unmapped(a) {
  arguments[0] = 2;
  delete arguments[0];
  arguments[0] = 3;
  a = a * 10;
  return a + ' ' + arguments[0];
}
print(unmapped(1));

// Strict functions and non-simple parameters are never mapped.
function strict(a) {
  'use strict';
  arguments[0] = 9;
  return a + ' ' + arguments[0];
}
print(strict(1));
function withDefault(a = 0) {
  a = 9;
  return a + ' ' + arguments[0];
}
print(withDefault(1));

// callee.
function self() { return arguments.callee === self; }
print(self());
function strictCallee() {
  'use strict';
  try {
    return arguments.callee;
  } catch (e) {
    return e.name;
  }
}
print(strictCallee());

// Closures and arrows reach the same object.
function closures(a) {
  var get = function () { return a; };
  var set = function (v) { a = v; };
  arguments[0] = 'x';
  var first = get();
  set('y');
  return first + arguments[0] + (() => arguments.length)();
}
print(closures(1, 2));

// Each call gets its own object.
function make() { return arguments; }
print(make(1) !== make(1));

// Lexical `this`.
var top = this;
print((() => this)() === top);
var o = {
  v: 42,
  m: function () { return (() => (() => this.v)())(); },
};
print(o.m());
function Box(v) {
  this.v = v;
  var read = () => this.v;
  this.copy = read();
}
print(new Box(7).copy);
function sloppyThis() { return (() => this)() === top; }
print(sloppyThis());
