// Symbols as property keys.
const s1 = Symbol('one');
const s2 = Symbol('two');
const o = { a: 1, [s1]: 'first', b: 2 };
o[s2] = 'second';
o[2] = 'index';
print([o[s1], o[s2], s1 in o, Symbol('one') in o].join(' '));

// String-keyed reflection skips symbols; the symbol list keeps creation order.
print(Object.keys(o).join());
print(Object.getOwnPropertyNames(o).join());
const syms = Object.getOwnPropertySymbols(o);
print([syms.length, syms[0] === s1, syms[1] === s2].join(' '));

// Symbols are never coerced to strings when used as keys.
const tag = Symbol('tag');
const obj = {};
obj[tag] = 1;
print([obj['Symbol(tag)'] === undefined, obj.hasOwnProperty(tag)].join(' '));

// Descriptors on symbol keys.
Object.defineProperty(obj, s1, { value: 5, enumerable: false });
const d = Object.getOwnPropertyDescriptor(obj, s1);
print([d.value, d.enumerable, d.writable, d.configurable].join(' '));
print(obj.propertyIsEnumerable(s1) + ' ' + obj.propertyIsEnumerable(tag));

// Deleting a symbol key.
print([delete obj[tag], tag in obj].join(' '));

// Object.assign copies enumerable symbol keys.
const src = { [s2]: 'copied', plain: 1 };
Object.defineProperty(src, s1, { value: 'hidden', enumerable: false });
const copy = Object.assign({}, src);
print([copy[s2], copy[s1] === undefined, copy.plain].join(' '));

// Symbol keys in classes, getters and computed methods.
const method = Symbol('method');
const prop = Symbol('prop');
class C {
  [method]() { return 'called'; }
  get [prop]() { return 'got'; }
  static [method]() { return 'static'; }
}
const c = new C();
print([c[method](), c[prop], C[method]()].join(' '));
print(Object.getOwnPropertySymbols(C.prototype).length);

// Function name inferred from a symbol key.
const named = { [s1]() {}, [none()]: function () {} };
function none() { return Symbol(); }
print(named[s1].name);
print(JSON.stringify(Object.getOwnPropertySymbols(named).map((k) => named[k].name)));
