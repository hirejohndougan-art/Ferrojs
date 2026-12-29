// Which function an `arguments` reference names, and which functions
// get an unmapped object.

// Arrows have no arguments of their own.
function arrows(a) {
  var f = () => arguments[0];
  var g = (x) => (() => arguments.length)();
  return f(99) + ' ' + g(1, 2, 3);
}
print(arrows('outer', 'b'));

// Nested functions have their own.
function nested() {
  function inner() { return arguments.length; }
  return arguments.length + ' ' + inner(1, 2, 3, 4);
}
print(nested(1));

// Methods, getters, setters and constructors.
var obj = {
  m() { return arguments.length; },
  get g() { return arguments.length; },
  set s(v) { this.seen = arguments.length + ':' + arguments[0]; },
};
obj.s = 'v';
print(obj.m(1, 2) + ' ' + obj.g + ' ' + obj.seen);
function Ctor() { this.n = arguments.length; }
print(new Ctor(1, 2, 3).n);
class K {
  constructor() { this.n = arguments.length; }
  method(a) {
    a = 'changed';
    return arguments[0];
  }
}
print(new K(1).n + ' ' + new K().method('orig'));

// Class bodies are strict: never mapped.
class Strict {
  static m(a) {
    arguments[0] = 'elem';
    return a;
  }
}
print(Strict.m('param'));

// Unmapped when parameters are not simple.
function rest(a, ...more) {
  a = 'changed';
  return arguments[0] + ' ' + arguments.length + ' ' + more.length;
}
print(rest('orig', 2, 3));
function pattern(a, { b }) {
  a = 'changed';
  return arguments[0] + ' ' + b;
}
print(pattern('orig', { b: 'B' }));
function defaults(a, b = a) {
  arguments[0] = 'elem';
  return a + ' ' + b + ' ' + arguments.length;
}
print(defaults('orig'));

// arguments can be used in a default value.
function inDefault(a, b = arguments.length) { return b; }
print(inDefault(1) + ' ' + inDefault(1, undefined, 3));

// Generators and async functions get an arguments object too.
function* gen(a) {
  yield arguments.length;
  a = 'changed';
  yield arguments[0];
}
var it = gen('orig', 2);
print(it.next().value + ' ' + it.next().value);
async function asyncFn(a) {
  await null;
  a = 'after await';
  return arguments[0] + ' ' + arguments.length;
}
asyncFn('before', 1).then(function (v) { print(v); });

// The object outlives the call.
function keep(a) {
  return function () { a = a + 1; return arguments.length + ' ' + a; };
}
var k = keep(1);
k();
print(k(1, 2));
function leak(a) { return [arguments, function () { return a; }]; }
var pair = leak('orig');
pair[0][0] = 'via object';
print(pair[1]());
