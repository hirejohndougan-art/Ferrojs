// Symbols (task 1.13c). No array literals: they come with 1.12b.
var s1 = Symbol('desc');
var s2 = Symbol('desc');
var s3 = Symbol();
print(typeof s1);
print((s1 === s2) + ' ' + (s1 === s1) + ' ' + Object.is(s1, s1));
print(s1.toString() + ' ' + String(s3) + ' ' + String(s2));
print(s1.description + ' ' + s3.description + ' ' + Symbol('').description.length);
print(Symbol(undefined).description + ' ' + Symbol(null).description + ' ' + Symbol(12).description);
try { new Symbol(); } catch (e) { print('new: ' + e.name); }
try { s1 + ''; } catch (e) { print('concat: ' + (e instanceof TypeError ? 'TypeError' : typeof e)); }
try { String(Object.create(null, { toString: { value: function () { return s1; } } })); }
catch (e) { print('ToString: ' + e.name); }

// Registry.
var r1 = Symbol.for('app');
print((Symbol.for('app') === r1) + ' ' + Symbol.keyFor(r1) + ' ' + Symbol.keyFor(s1) +
  ' ' + r1.description);
try { Symbol.keyFor('app'); } catch (e) { print('keyFor: ' + e.name); }

// Well-known symbols.
print(typeof Symbol.iterator + ' ' + Symbol.iterator.toString() + ' ' +
  Symbol.toStringTag.description + ' ' + (Symbol.iterator === Symbol.iterator));
var wk = Object.getOwnPropertyDescriptor(Symbol, 'iterator');
print(wk.writable + ' ' + wk.enumerable + ' ' + wk.configurable);

// Symbol-keyed properties.
var o = { a: 1 };
o[s1] = 'one';
o[s2] = 'two';
Object.defineProperty(o, s3, { value: 'hidden', enumerable: false });
var lit = { [s1]: 'lit', b: 2 };
print(o[s1] + ' ' + o[s2] + ' ' + o[s3] + ' ' + lit[s1] + ' ' + (s1 in o) + ' ' + (Symbol() in o));
print(Object.keys(o).length + ' ' + Object.getOwnPropertyNames(o).length + ' ' +
  Object.getOwnPropertySymbols(o).length);
var syms = Object.getOwnPropertySymbols(o);
print((syms[0] === s1) + ' ' + (syms[1] === s2) + ' ' + (syms[2] === s3));
print(o.hasOwnProperty(s1) + ' ' + o.propertyIsEnumerable(s3) + ' ' + Object.hasOwn(o, s2));
print(delete o[s2]);
print(Object.getOwnPropertySymbols(o).length + ' ' + o[s2]);
var g = { get [s1]() { return 'getter'; } };
print(g[s1]);
var copy = Object.assign({}, o);
print(copy[s1] + ' ' + copy[s3]);
var fr = Object.freeze({ [s1]: 1 });
fr[s1] = 2;
print(fr[s1] + ' ' + Object.isFrozen(fr));
var d = Object.getOwnPropertyDescriptors(o);
print(d[s1].value + ' ' + d[s3].enumerable);

// Symbol.prototype and toString tags.
print(Object.prototype.toString.length + ' ' + String(Symbol.prototype[Symbol.toStringTag]));
var tagged = {};
tagged[Symbol.toStringTag] = 'Custom';
print(String(tagged));
var getTag = {};
Object.defineProperty(getTag, Symbol.toStringTag, { get: function () { return 'Got'; } });
print(String(getTag));
print(s1.valueOf() === s1);
print(Symbol.prototype[Symbol.toPrimitive].name + ' ' + Symbol.length + ' ' + Symbol.for.length);
var desc = Object.getOwnPropertyDescriptor(Symbol.prototype, 'description');
print(typeof desc.get + ' ' + desc.set + ' ' + desc.configurable + ' ' + desc.get.name);
