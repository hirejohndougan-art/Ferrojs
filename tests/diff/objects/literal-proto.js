// `__proto__` in object literals (Annex B.3.1) and what depends on it.

function keysOf(o) {
  var out = [];
  var ks = Object.getOwnPropertyNames(o);
  for (var i = 0; i < ks.length; i++) out.push(ks[i]);
  return out.join(',');
}

// `__proto__: value` sets the prototype; it is not an own property.
var base = { hello: function () { return 'hello from base'; } };
var withProto = { __proto__: base, own: 1 };
print(Object.getPrototypeOf(withProto) === base);
print(withProto.hello());
print(keysOf(withProto));
print(Object.prototype.hasOwnProperty.call(withProto, '__proto__'));

// The string form sets the prototype as well.
var quoted = { '__proto__': base };
print(Object.getPrototypeOf(quoted) === base);

// `__proto__: null` makes an object with no prototype.
var bare = { __proto__: null, x: 1 };
print(Object.getPrototypeOf(bare) === null);
print('toString' in bare);

// A non-object, non-null value is ignored.
var ignored = { __proto__: 5 };
print(Object.getPrototypeOf(ignored) === Object.prototype);
var ignoredStr = { __proto__: 'str' };
print(Object.getPrototypeOf(ignoredStr) === Object.prototype);

// Computed, shorthand and method forms of the name are own properties.
var __proto__ = 7;
var shorthand = { __proto__ };
print(Object.getPrototypeOf(shorthand) === Object.prototype);
print(Object.prototype.hasOwnProperty.call(shorthand, '__proto__') + ' ' + shorthand.__proto__);
var computed = { ['__proto__']: base };
print(Object.getPrototypeOf(computed) === Object.prototype);
print(Object.prototype.hasOwnProperty.call(computed, '__proto__'));
var methodNamed = { __proto__() { return 'method'; } };
print(Object.getPrototypeOf(methodNamed) === Object.prototype);
print(typeof Object.getOwnPropertyDescriptor(methodNamed, '__proto__').value);

// `super` in object-literal methods follows the literal's prototype.
var parent = { who() { return 'parent'; }, greet() { return 'p:' + this.tag; } };
var kid = {
  __proto__: parent,
  tag: 'kid',
  who() { return 'kid>' + super.who(); },
  greet() { return super.greet() + '!'; },
};
print(kid.who() + ' ' + kid.greet());
var borrowed = { tag: 'borrowed', greet: kid.greet };
print(borrowed.greet());
Object.setPrototypeOf(kid, { who() { return 'swapped'; } });
print(kid.who());

