// Mapped arguments objects (ECMA-262 §10.4.4.7, §10.4.4.2-5): which
// operations keep a parameter aliased to its element and which end it.

// Writes go both ways while mapped.
function both(a, b, c) {
  a = 'a1';
  arguments[1] = 'b1';
  return [a, b, c, arguments[0], arguments[1], arguments[2]].join();
}
print(both(1, 2, 3));

// More arguments than parameters: the extra ones are plain elements.
function extra(a) {
  arguments[1] = 'two';
  a = 'one';
  return arguments[0] + arguments[1] + arguments[2] + arguments.length;
}
print(extra(1, 2, 3));

// An element added past argc does not create a mapping.
function grow(a, b) {
  arguments[1] = 'late';
  return String(b) + ' ' + arguments[1] + ' ' + arguments.length;
}
print(grow(1));
function growLength(a, b) {
  arguments.length = 2;
  arguments[1] = 'late';
  b = 'param';
  return String(arguments[1]) + ' ' + arguments.length;
}
print(growLength(1));

// defineProperty with a value updates the parameter while mapped.
function defineValue(a) {
  Object.defineProperty(arguments, '0', { value: 'defined' });
  var first = a;
  a = 'after';
  return first + ' ' + arguments[0];
}
print(defineValue(1));

// defineProperty making the element non-writable unmaps it; the
// element keeps the value it had, the parameter goes its own way.
function defineReadOnly(a) {
  Object.defineProperty(arguments, '0', { writable: false });
  a = 'param';
  return a + ' ' + arguments[0];
}
print(defineReadOnly(1));
function defineReadOnlyValue(a) {
  Object.defineProperty(arguments, '0', { value: 'v', writable: false });
  var first = a;
  a = 'param';
  return first + ' ' + a + ' ' + arguments[0];
}
print(defineReadOnlyValue(1));

// Non-enumerable or non-configurable alone keeps the mapping.
function defineHidden(a) {
  Object.defineProperty(arguments, '0', { enumerable: false });
  a = 'still';
  return arguments[0] + ' ' + Object.keys(arguments).length;
}
print(defineHidden(1, 2));
function defineFixed(a) {
  Object.defineProperty(arguments, '0', { configurable: false });
  a = 'still';
  var d = Object.getOwnPropertyDescriptor(arguments, '0');
  return arguments[0] + ' ' + d.configurable + ' ' + d.writable;
}
print(defineFixed(1));

// Freeze and seal.
function frozen(a, b) {
  Object.freeze(arguments);
  a = 'p';
  var w;
  try { arguments[1] = 'x'; w = 'no throw'; } catch (e) { w = e.name; }
  return a + ' ' + arguments[0] + ' ' + arguments[1] + ' ' + w + ' ' +
    Object.isFrozen(arguments);
}
print(frozen(1, 2));
function sealed(a) {
  Object.seal(arguments);
  a = 'p';
  delete arguments[0];
  return arguments[0] + ' ' + Object.isSealed(arguments);
}
print(sealed(1));
function noExtend(a) {
  Object.preventExtensions(arguments);
  arguments[3] = 'x';
  a = 'p';
  return arguments[0] + ' ' + (3 in arguments) + ' ' + arguments.length;
}
print(noExtend(1));

// Delete, then re-add: the new element is not mapped.
function readd(a) {
  delete arguments[0];
  a = 'param';
  arguments[0] = 'elem';
  a = a + '!';
  return a + ' ' + arguments[0] + ' ' + (0 in arguments);
}
print(readd(1));

// Unmapping one parameter leaves the others mapped.
function oneOf(a, b, c) {
  delete arguments[1];
  a = 'A'; b = 'B'; c = 'C';
  return [arguments[0], arguments[1], arguments[2]].join('|');
}
print(oneOf(1, 2, 3));

// The mapping survives closures, nested blocks and loops.
function closure(a) {
  var inc = function () { a++; };
  for (var i = 0; i < 3; i++) inc();
  {
    arguments[0] *= 10;
  }
  return a + ' ' + arguments[0];
}
print(closure(1));

// Compound and update operators go through the alias.
function compound(a, b) {
  a += 5;
  arguments[1] -= 1;
  a++;
  --arguments[1];
  return a + ' ' + b + ' ' + arguments[0] + ' ' + arguments[1];
}
print(compound(1, 10));

// Destructuring assignment to a mapped parameter.
function destructure(a, b) {
  [a, b] = [b, a];
  return arguments[0] + ' ' + arguments[1];
}
print(destructure('x', 'y'));
function destructureElement(a) {
  ({ v: arguments[0] } = { v: 'from object' });
  return a;
}
print(destructureElement(1));

// A parameter named `arguments` shadows the object.
function named(arguments) { return typeof arguments + ' ' + arguments; }
print(named(5));

// A function declaration named `arguments` replaces it too.
function declared() {
  function arguments() { return 'fn'; }
  return typeof arguments;
}
print(declared(1));

// `var arguments` without an initialiser keeps the object.
function varNoInit(a) {
  var arguments;
  return typeof arguments + ' ' + arguments.length;
}
print(varNoInit(1, 2));
function varInit(a) {
  var arguments = 'replaced';
  a = 'still a param';
  return arguments + ' ' + a;
}
print(varInit(1));
