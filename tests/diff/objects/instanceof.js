// `instanceof` (InstanceofOperator and OrdinaryHasInstance).

function A() {}
function B() {}
B.prototype = Object.create(A.prototype);
var b = new B();
print([b instanceof B, b instanceof A, b instanceof Object].join(' '));

// Primitives are never instances, even of their wrappers.
print([1 instanceof Number, 'x' instanceof String, true instanceof Boolean,
  null instanceof Object, undefined instanceof Object].join(' '));
print([new Number(1) instanceof Number, Object('x') instanceof String].join(' '));

// Objects with a null prototype, and functions as instances.
print(Object.create(null) instanceof Object);
print([A instanceof Object, (() => 1) instanceof Object, A instanceof A].join(' '));

// Changing the prototype after construction changes the answer.
var a = new A();
print(a instanceof A);
A.prototype = {};
print(a instanceof A);
Object.setPrototypeOf(a, A.prototype);
print(a instanceof A);

// The right side must be callable; its prototype must be an object.
try { ({}) instanceof {}; print('no throw'); } catch (e) { print('non-callable: ' + e.name); }
try { ({}) instanceof 5; print('no throw'); } catch (e) { print('number: ' + e.name); }
function BadProto() {}
BadProto.prototype = 3;
try { ({}) instanceof BadProto; print('no throw'); } catch (e) { print('bad prototype: ' + e.name); }
print(3 instanceof BadProto);

// An arrow function has no prototype property.
try { ({}) instanceof (() => {}); print('no throw'); } catch (e) { print('arrow: ' + e.name); }

// Bound functions defer to their target.
function Target() {}
var Bound = Target.bind(null, 1);
var t = new Target();
print((t instanceof Bound) + ' ' + (new Bound() instanceof Target));
var BoundTwice = Bound.bind(null);
print(t instanceof BoundTwice);

// Classes and subclasses.
class Base {}
class Derived extends Base {}
var dv = new Derived();
print([dv instanceof Derived, dv instanceof Base, new Base() instanceof Derived].join(' '));
print(Derived instanceof Object);

// A Symbol.hasInstance of undefined or null falls back to the prototype
// chain (script-defined ones: has-instance.js).
function Fallback() {}
Object.defineProperty(Fallback, Symbol.hasInstance, { value: undefined });
print(new Fallback() instanceof Fallback);
function FallbackNull() {}
Object.defineProperty(FallbackNull, Symbol.hasInstance, { value: null });
print(new FallbackNull() instanceof FallbackNull);

// The left side is evaluated before the right side.
var log = [];
function lhs() { log.push('lhs'); return {}; }
function rhs() { log.push('rhs'); return A; }
lhs() instanceof rhs();
print(log.join(','));

// Deep prototype chains.
var chain = {};
for (var i = 0; i < 50; i++) chain = Object.create(chain);
function Deep() {}
Deep.prototype = Object.getPrototypeOf(Object.getPrototypeOf(chain));
print(chain instanceof Deep);
