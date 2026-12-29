// Symbol values: identity, descriptions, the registry and typeof.
const a = Symbol('x');
const b = Symbol('x');
print([a === b, a === a, typeof a, typeof Symbol].join(' '));
print([String(a), a.toString(), a.description].join(' '));

const none = Symbol();
print([none.description === undefined, String(none)].join(' '));
const empty = Symbol('');
print([empty.description === '', JSON.stringify(String(empty))].join(' '));

// The description goes through ToString.
print([Symbol(42).description, Symbol(null).description, Symbol(undefined).description].join(' '));
print(Symbol({ toString() { return 'obj'; } }).description);

// Symbol.for and Symbol.keyFor share one registry.
const r1 = Symbol.for('app.key');
const r2 = Symbol.for('app.key');
print([r1 === r2, Symbol.keyFor(r1), Symbol.keyFor(a) === undefined].join(' '));
print([Symbol.for(1) === Symbol.for('1'), Symbol.for().description].join(' '));
print([Symbol.for('app.key') === Symbol('app.key')].join(' '));
try {
  Symbol.keyFor('app.key');
} catch (e) {
  print('keyFor ' + e.name);
}
print(Symbol.keyFor(Symbol.iterator) === undefined);

// Symbol is not a constructor.
try {
  new Symbol('n');
} catch (e) {
  print('new ' + e.name);
}

// Function properties of the constructor and prototype.
print([Symbol.length, Symbol.name, Symbol.for.length, Symbol.keyFor.length].join(' '));
print([Symbol.prototype.constructor === Symbol, Object.getPrototypeOf(a) === Symbol.prototype].join(' '));
