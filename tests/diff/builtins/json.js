// JSON.parse and JSON.stringify (task 1.13i).
print(JSON.stringify({ a: [1, 'x', null, true], b: {}, u: undefined, f() {} }));
print(JSON.stringify([undefined, function () {}, Symbol('s'), NaN, -Infinity, -0, 1e21, 1.5e-7]));
print(JSON.stringify({ a: 1, b: [1, 2, { c: 3 }], e: [], o: {} }, null, 2));
print(JSON.stringify({ a: 1, b: [1, 2] }, null, '--'));
print(JSON.stringify({ a: 1, b: [1] }, null, 'abcdefghijklmnop'));
print(JSON.stringify([1, [2]], null, 99).length);
print(JSON.stringify({ a: 1, b: 2, c: { a: 5, b: 6 }, 3: 'three' }, ['c', 'a', 3, 'a']));
print(JSON.stringify({ a: 1, b: 'x', c: [1, 2] }, (k, v) => (typeof v === 'number' ? v * 2 : v)));
print(JSON.stringify({ d: { toJSON(k) { return 'key=' + k; } }, n: [{ toJSON() { return undefined; } }] }));
print(JSON.stringify([new Number(3), new String('s'), new Boolean(false), Object(Symbol('q'))]));
print(JSON.stringify('tab\t quote" backslash\\ nl\n bell\u0007 ls\u2028 emoji😀 ' + JSON.parse('"\\udc00\\ud800"')));
print(JSON.stringify(undefined) + ' ' + JSON.stringify(function () {}) + ' ' + JSON.stringify(Symbol()));
print(JSON.stringify({ b: 1, a: 2, 1: 3, 0: 4 }));
const cyc = { list: [] };
cyc.list.push(cyc);
try {
  JSON.stringify(cyc);
} catch (e) {
  print(e.name);
}
const shared = { x: 1 };
print(JSON.stringify({ p: shared, q: shared, r: [shared, shared] }));

print(JSON.stringify(JSON.parse('{"a":[1,2,{"b":null}],"c":"\\u0041\\n\\/","d":-0.5e2,"a":9}')));
print(JSON.parse(' \t\r\n[1, 2 , 3 ]\n ').length + ' ' + 1 / JSON.parse('-0') + ' ' + JSON.parse('1E400'));
['{', '[1,]', '{"a":1,}', '01', '1.', '.5', '-', '+1', '"\t"', 'tru', '"\\x"', '{a:1}', '', '1 2', "'a'", '"\\u12"', 'nul', '[1]]', '\u00a01'].forEach(function (bad) {
  try {
    JSON.parse(bad);
    print('parsed ' + bad);
  } catch (e) {
    print(e.name);
  }
});
const revived = JSON.parse('{"a":{"b":[1,2,3]},"c":4,"d":"x"}', function (k, v) {
  if (k === 'c') return undefined;
  if (typeof v === 'number') return v + 1;
  if (k === '') return [Object.keys(v).join(), this[''] === v];
  return v;
});
print(JSON.stringify(revived));
const proto = JSON.parse('{"__proto__": 1, "x": {"__proto__": null}}');
print(Object.keys(proto).join() + ' ' + (Object.getPrototypeOf(proto) === Object.prototype) + ' ' + proto.x.__proto__);
print(Object.prototype.toString.call(JSON) + ' ' + JSON.parse.length + ' ' + JSON.stringify.length);
print(JSON.stringify(JSON.parse('{"big":123456789012345678901234567890,"neg":-1.25e-5,"esc":"\\b\\f\\r\\t\\"\\\\"}')));
let deep = '';
for (let i = 0; i < 500; i++) deep += '[';
for (let i = 0; i < 500; i++) deep += ']';
print(JSON.stringify(JSON.parse(deep)).length);
