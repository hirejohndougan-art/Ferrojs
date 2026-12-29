// InstanceofOperator step 2: a Symbol.hasInstance method decides.
const Even = { [Symbol.hasInstance](n) { return n % 2 === 0; } };
print([2 instanceof Even, 3 instanceof Even].join(' '));

// The result goes through ToBoolean.
const Truthy = { [Symbol.hasInstance]() { return 'yes'; } };
const Falsy = { [Symbol.hasInstance]() { return 0; } };
print([1 instanceof Truthy, 1 instanceof Falsy].join(' '));

// The method gets the target as `this` and the value as its argument.
let seen;
const Spy = { [Symbol.hasInstance](v) { seen = [this === Spy, v]; return true; } };
print(['probe' instanceof Spy, seen.join()].join(' '));

// A class can override it with a static method.
class Never {
  static [Symbol.hasInstance]() { return false; }
}
print(new Never() instanceof Never);

// A non-callable Symbol.hasInstance is a TypeError.
try {
  ({}) instanceof { [Symbol.hasInstance]: 1 };
} catch (e) {
  print('not callable ' + e.name);
}

// Function.prototype[@@hasInstance] is OrdinaryHasInstance.
const fh = Function.prototype[Symbol.hasInstance];
function F() {}
print([typeof fh, fh.call(F, new F()), fh.call(F, {}), fh.call({}, {})].join(' '));
const d = Object.getOwnPropertyDescriptor(Function.prototype, Symbol.hasInstance);
print([d.writable, d.enumerable, d.configurable, fh.name, fh.length].join(' '));
