// Property lookup along prototype chains built with constructors, shadowing,
// accessors found on a prototype, `new` with return overrides, instanceof,
// and objects growing many properties. Written without array literals so
// it runs before task 1.12b.

function Animal(name) {
  this.name = name;
}
Animal.prototype.kind = 'animal';
Animal.prototype.describe = function () {
  return this.name + ' is a ' + this.kind;
};

function Dog(name) {
  this.name = name;
  this.kind = 'dog';
}
Dog.prototype = new Animal('proto');
Dog.prototype.bark = function () {
  return this.name + ' barks';
};

const a = new Animal('cat');
const d = new Dog('rex');
print(a.describe());
print(d.describe());
print(d.bark());
print((d instanceof Dog) + ' ' + (d instanceof Animal) + ' ' + (a instanceof Dog));

// Shadowing: writing an own property hides the prototype's; deleting it
// shows the prototype's again.
const proto = { x: 1, y: 2 };
function Make() {}
Make.prototype = proto;
const m = new Make();
print(m.x + ' ' + m.y);
m.x = 10;
print(m.x + ' ' + proto.x);
delete m.x;
print(m.x);
proto.y = 20;
print(m.y);

// A setter on the prototype runs instead of creating an own property.
let stored = 'none';
const withSetter = {
  set v(val) {
    stored = 'set ' + val;
  },
  get v() {
    return 'got ' + stored;
  },
};
function Uses() {}
Uses.prototype = withSetter;
const u = new Uses();
u.v = 5;
print(stored + ' | ' + u.v + ' | ' + ('v' in u));

// A getter-only accessor on the prototype: assignment is ignored in sloppy
// code and throws in strict code.
const getterOnly = {
  get ro() {
    return 'read-only';
  },
};
function G() {}
G.prototype = getterOnly;
const g = new G();
g.ro = 'changed';
print(g.ro);
function strictWrite(o) {
  'use strict';
  try {
    o.ro = 'changed';
    return 'no throw';
  } catch (e) {
    return e.name;
  }
}
print(strictWrite(g));

// `new` returns the constructed object unless the constructor returns an
// object.
function ReturnsObject() {
  this.a = 1;
  return { b: 2 };
}
function ReturnsPrimitive() {
  this.a = 1;
  return 42;
}
const ro = new ReturnsObject();
const rp = new ReturnsPrimitive();
print(ro.a + ' ' + ro.b + ' ' + rp.a + ' ' + rp.b);

// Calling a non-constructor with new throws a TypeError.
try {
  new (() => 1)();
} catch (e) {
  print('arrow ' + e.name);
}
const method = { m() {} }.m;
try {
  new method();
} catch (e) {
  print('method ' + e.name);
}

// Deep chains: lookups walk many prototypes.
let base = { depth: 0, root: 'root' };
for (let i = 1; i <= 50; i++) {
  const Link = function () {};
  Link.prototype = base;
  const next = new Link();
  next.depth = i;
  base = next;
}
print(base.depth + ' ' + base.root);

// Many properties on one object, with numeric-looking and plain keys.
const big = {};
for (let i = 0; i < 300; i++) big['k' + i] = i;
for (let i = 0; i < 50; i++) big[i] = 'n' + i;
let sum = 0;
for (let i = 0; i < 300; i++) sum += big['k' + i];
print(sum + ' ' + big[7] + ' ' + big['7'] + ' ' + big.k299);
for (let i = 0; i < 300; i += 2) delete big['k' + i];
let left = 0;
for (let i = 0; i < 300; i++) if ('k' + i in big) left++;
print(left + ' ' + big.k1 + ' ' + big.k2);

// Methods share their prototype; each instance has its own fields.
function Point(x, y) {
  this.x = x;
  this.y = y;
}
Point.prototype.len2 = function () {
  return this.x * this.x + this.y * this.y;
};
const p1 = new Point(3, 4);
const p2 = new Point(6, 8);
print(p1.len2() + ' ' + p2.len2() + ' ' + (p1.len2 === p2.len2));
