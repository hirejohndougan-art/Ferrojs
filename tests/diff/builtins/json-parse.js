// JSON.parse: the grammar's edges, duplicate keys, and the reviver walk
// (InternalizeJSONProperty, ECMA-262 25.5.1). Side task side-json-corpus.

// Whitespace is only space, tab, CR and LF.
[' ', '\t', '\r', '\n', '\v', '\f', '\u00a0', '\u2028', '\ufeff'].forEach(function (ws) {
  let r;
  try {
    r = JSON.parse(ws + '1' + ws);
  } catch (e) {
    r = e.name;
  }
  print(ws.charCodeAt(0).toString(16) + ' ' + r);
});

// Numbers.
print(['0', '-0', '1e3', '1E+3', '1e-3', '-1.5E-2', '12345678901234567890', '0.1', '1e999', '-1e999', '5e-324', '2e-324']
  .map((s) => {
    const n = JSON.parse(s);
    return Object.is(n, -0) ? '-0' : String(n);
  }).join(' '));
['00', '-01', '1e', '1e+', '0x10', 'Infinity', 'NaN', '-', '1.e1', '.1', '+0', '1_000', '- 1'].forEach(function (bad) {
  try {
    JSON.parse(bad);
    print('parsed ' + bad);
  } catch (e) {
    print(bad + ' ' + e.name);
  }
});

// Strings: every short escape, \u escapes (including lone and paired
// surrogates), and raw control characters rejected (but DEL accepted).
const s = JSON.parse('"\\"\\\\\\/\\b\\f\\n\\r\\t\\u0041\\u00e9\\ud83d\\ude00\\ud800\\uDFFF"');
const units = [];
for (let i = 0; i < s.length; i++) units.push(s.charCodeAt(i).toString(16));
print(s.length + ' ' + units.join(','));
for (let code = 0; code < 0x20; code += 7) {
  try {
    JSON.parse('"' + String.fromCharCode(code) + '"');
    print('raw ' + code + ' parsed');
  } catch (e) {
    print('raw ' + code + ' ' + e.name);
  }
}
print(JSON.parse('"\u007f\u2028\u2029"').length);
['"\\a"', '"\\u00G0"', '"\\U0041"', '"abc', '"\\', '"\\u"', "'x'"].forEach(function (bad) {
  try {
    JSON.parse(bad);
    print('parsed ' + bad);
  } catch (e) {
    print(e.name);
  }
});

// Literals are case-sensitive and must stand alone.
['true', 'false', 'null', 'True', 'NULL', 'nulll', 'truefalse', 'undefined'].forEach(function (lit) {
  try {
    print(lit + ' -> ' + JSON.parse(lit));
  } catch (e) {
    print(lit + ' -> ' + e.name);
  }
});

// Objects: duplicate keys keep the last value but the first position;
// integer-like keys are ordered first; "__proto__" is an ordinary own
// property; keys may be any string.
const dup = JSON.parse('{"b":1,"a":2,"b":3,"10":4,"2":5,"":6,"__proto__":{"x":1}}');
print(Object.keys(dup).map((k) => JSON.stringify(k)).join(','));
print(dup.b + ' ' + dup[''] + ' ' + (Object.getPrototypeOf(dup) === Object.prototype) + ' ' + Object.prototype.hasOwnProperty.call(dup, '__proto__'));
const p = Object.getOwnPropertyDescriptor(dup, 'a');
print([p.writable, p.enumerable, p.configurable].join());
print(Array.isArray(JSON.parse('[]')) + ' ' + JSON.parse('[[],[[]],{}]').length + ' ' + Object.keys(JSON.parse('{}')).length);
['{"a" 1}', '{"a":}', '{,}', '{"a":1 "b":2}', '[,1]', '[1 2]', '{1:2}', '["a":1]', '{"a":1}x', '['].forEach(function (bad) {
  try {
    JSON.parse(bad);
    print('parsed ' + bad);
  } catch (e) {
    print(e.name);
  }
});

// The text argument goes through ToString.
print(JSON.parse(123) + ' ' + JSON.parse(true) + ' ' + JSON.parse(null) + ' ' + JSON.parse({ toString() { return '[7]'; } })[0]);
try {
  JSON.parse(undefined);
} catch (e) {
  print('undefined ' + e.name);
}

// The reviver walks depth-first; keys of each object in property order,
// arrays by index; `this` is the holder; the root comes last with key ''.
const visits = [];
JSON.parse('{"z":{"y":1,"1":2},"a":[3,{"b":4}],"0":5}', function (k, v) {
  const holder = Array.isArray(this) ? 'arr' : k === '' ? 'root' : 'obj';
  visits.push(JSON.stringify(k) + '@' + holder);
  return v;
});
print(visits.join(' '));

// Returning undefined deletes the property; in arrays that leaves a hole.
const holed = JSON.parse('[1,2,3,{"keep":1,"drop":2}]', function (k, v) {
  return k === '1' || k === 'drop' ? undefined : v;
});
print(holed.length + ' ' + (1 in holed) + ' ' + Object.keys(holed[3]).join());

// The reviver can change siblings it has not reached yet; the walk sees
// the new value. It can also add keys, which are not visited (the key
// list was taken before the walk of that object).
const later = [];
const out = JSON.parse('{"a":1,"b":2,"c":3}', function (k, v) {
  later.push(k + '=' + JSON.stringify(v));
  if (k === 'a') {
    this.b = 20;
    this.added = 'new';
  }
  if (k === 'b') delete this.c;
  return v;
});
print(later.join(' '));
print(JSON.stringify(out));

// Values returned by the reviver are not walked again.
const replaced = JSON.parse('{"x":1}', function (k, v) {
  if (k === 'x') return { inner: 'not visited' };
  if (k === 'inner') return 'visited';
  return v;
});
print(replaced.x.inner);

// A reviver error propagates; a non-callable reviver is ignored.
try {
  JSON.parse('[1]', function () {
    throw new RangeError('stop');
  });
} catch (e) {
  print('reviver threw ' + e.name);
}
print(JSON.parse('[1,2]', 'not a function').length + ' ' + JSON.parse('{"a":1}', {}).a);

// The root holder is a fresh ordinary object with one property ''.
JSON.parse('5', function (k, v) {
  if (k === '') {
    print(Object.keys(this).join('|') + ' ' + JSON.stringify(Object.getOwnPropertyDescriptor(this, '')) +
      ' ' + (Object.getPrototypeOf(this) === Object.prototype));
  }
  return v;
});

// Round trip of nested data.
const data = { list: [1, 'two', null, true, { deep: [[], {}] }], num: -12.5e-3, str: 'é\u2028"' };
print(JSON.stringify(JSON.parse(JSON.stringify(data))) === JSON.stringify(data));
