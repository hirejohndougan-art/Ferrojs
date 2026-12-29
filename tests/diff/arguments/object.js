// The arguments object as an ordinary object: its properties, its
// prototype, iteration, and use by generic built-ins.

function props() {
  var d = Object.getOwnPropertyDescriptor(arguments, 'length');
  var c = Object.getOwnPropertyDescriptor(arguments, 'callee');
  var e = Object.getOwnPropertyDescriptor(arguments, '0');
  return [
    d.value, d.writable, d.enumerable, d.configurable,
    c.value === props, c.writable, c.enumerable, c.configurable,
    e.value, e.writable, e.enumerable, e.configurable,
  ].join();
}
print(props('x', 'y'));

function strictProps() {
  'use strict';
  var c = Object.getOwnPropertyDescriptor(arguments, 'callee');
  return [
    typeof c.get, c.get === c.set, c.enumerable, c.configurable,
    'value' in c,
  ].join();
}
print(strictProps());

// The strict callee thrower is %ThrowTypeError%, shared and frozen.
function strictThrower() {
  'use strict';
  return Object.getOwnPropertyDescriptor(arguments, 'callee').get;
}
var t1 = strictThrower();
var t2 = strictThrower();
print(t1 === t2);
print(Object.isFrozen(t1) + ' ' + Object.isExtensible(t1));
try { t1(); } catch (e) { print(e.name); }
(function () {
  'use strict';
  try { arguments.callee = 1; } catch (e) { print('set ' + e.name); }
})();

// Prototype and class.
function proto() { return Object.getPrototypeOf(arguments) === Object.prototype; }
print(proto());
function tag() { return Object.prototype.toString.call(arguments); }
print(tag());
function strictTag() { 'use strict'; return Object.prototype.toString.call(arguments); }
print(strictTag());
function notArray() { return Array.isArray(arguments) + ' ' + (arguments instanceof Object); }
print(notArray());

// Own keys: indices, then length and callee, then @@iterator.
function keys() {
  return Object.getOwnPropertyNames(arguments).join() + ' ' +
    Object.keys(arguments).join() + ' ' +
    Object.getOwnPropertySymbols(arguments).length;
}
print(keys('a', 'b'));
function strictKeys() {
  'use strict';
  return Object.getOwnPropertyNames(arguments).join();
}
print(strictKeys('a'));
function extraKeys() {
  arguments.extra = 1;
  arguments[5] = 'five';
  return Object.keys(arguments).join();
}
print(extraKeys('a'));

// @@iterator is Array.prototype.values, and iterates up to length.
function iter() {
  return (arguments[Symbol.iterator] === Array.prototype.values) + ' ' +
    Object.getOwnPropertyDescriptor(arguments, Symbol.iterator).enumerable;
}
print(iter());
function spread() { return [...arguments].length + ' ' + Math.max(...arguments); }
print(spread(4, 9, 2));
function iterLength() {
  arguments.length = 2;
  return [...arguments].join();
}
print(iterLength('a', 'b', 'c'));
function iterLonger() {
  arguments.length = 3;
  return [...arguments].map(String).join();
}
print(iterLonger('a'));
function destructured() {
  var [first, , third = 'dflt', ...rest] = arguments;
  return first + ' ' + third + ' ' + rest.length;
}
print(destructured(1, 2));

// Generic Array.prototype methods.
function slice() { return Array.prototype.slice.call(arguments, 1).join(); }
print(slice(1, 2, 3));
function join() { return Array.prototype.join.call(arguments, '+'); }
print(join('a', 'b', 'c'));
function indexOf() { return Array.prototype.indexOf.call(arguments, 'b'); }
print(indexOf('a', 'b'));
function mapIt() {
  return Array.prototype.map.call(arguments, function (x) { return x * 2; }).join();
}
print(mapIt(1, 2, 3));
function pushIt() {
  Array.prototype.push.call(arguments, 'pushed');
  return arguments.length + ' ' + arguments[arguments.length - 1];
}
print(pushIt(1));
function reverseIt(a, b) {
  Array.prototype.reverse.call(arguments);
  return a + ' ' + b;
}
print(reverseIt(1, 2));
function sortIt(a, b, c) {
  Array.prototype.sort.call(arguments);
  return [a, b, c].join();
}
print(sortIt(3, 1, 2));
function arrayFromApply() {
  return Array.prototype.concat.apply([], arguments).length;
}
print(arrayFromApply(1, [2, 3], 4));

// Passing arguments on: apply, call with spread, and Reflect.
function inner() { return Array.prototype.join.call(arguments, ','); }
function outer() { return inner.apply(null, arguments); }
print(outer(1, 2, 3));
function outerSpread() { return inner(...arguments, 'end'); }
print(outerSpread(1));

// JSON and object spread see the indices only.
function json() { return JSON.stringify(arguments); }
print(json(1, 'a'));
function assign() { return Object.keys(Object.assign({}, arguments)).join(); }
print(assign(1, 2));

// length is an ordinary data property.
function setLength() {
  arguments.length = 10;
  var a = arguments.length;
  delete arguments.length;
  return a + ' ' + arguments.length + ' ' + ('length' in arguments);
}
print(setLength(1));
function callee() {
  delete arguments.callee;
  return 'callee' in arguments;
}
print(callee());

// Each call, recursion included, has its own object.
function depth(n) {
  if (n === 0) return arguments.length;
  var mine = arguments;
  var inner = depth(n - 1, 'x', 'y');
  return inner + ' ' + mine[0] + ' ' + (mine === arguments);
}
print(depth(2));
