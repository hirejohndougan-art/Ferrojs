// Script-defined Symbol.hasInstance (InstanceofOperator step 2).

// Symbol.hasInstance overrides the check, and its result is converted to boolean.
var calls = [];
var Even = {
  [Symbol.hasInstance](v) { calls.push(typeof v); return v % 2 === 0; },
};
print([2 instanceof Even, 3 instanceof Even, 'x' instanceof Even].join(' ') + ' ' + calls.join(','));
var Truthy = { [Symbol.hasInstance]() { return 'yes'; } };
var Falsy = { [Symbol.hasInstance]() { return 0; } };
print((1 instanceof Truthy) + ' ' + (1 instanceof Falsy));

class Static {
  static [Symbol.hasInstance](v) { return v === 'magic'; }
}
print(('magic' instanceof Static) + ' ' + (new Static() instanceof Static));

// A non-callable Symbol.hasInstance throws; null and undefined fall back.
// Exceptions from Symbol.hasInstance propagate.
var Thrower = { [Symbol.hasInstance]() { throw new RangeError('no'); } };
try { 1 instanceof Thrower; } catch (e) { print('propagated: ' + e.name); }

// A non-callable Symbol.hasInstance throws a TypeError.
var NotCallable = { [Symbol.hasInstance]: 1 };
try { ({}) instanceof NotCallable; print('no throw'); } catch (e) { print('hasInstance 1: ' + e.name); }

// It gets the right side as `this`, and an inherited one is found.
var seen = null;
var Parent = { [Symbol.hasInstance](v) { seen = this; return true; } };
var Child = Object.create(Parent);
print((0 instanceof Child) + ' ' + (seen === Child));

// A bound function's own Symbol.hasInstance is used before its target.
function Plain() {}
var BoundPlain = Plain.bind(null);
Object.defineProperty(BoundPlain, Symbol.hasInstance, { value: function () { return true; } });
print(({}) instanceof BoundPlain);
