// String equality and relational comparison by code unit: short and
// long strings, ropes built by appending (before and after a comparison
// flattens them), two-byte text, prefixes and surrogates.
function build(unit, n) {
  let s = '';
  for (let i = 0; i < n; i++) s += unit;
  return s;
}

const a = build('ab', 40);
const b = build('ab', 40);
print(a === b);
print(a == b);
print(a !== b);
print(a < b);
print(a <= b);
print(a > b);
print(a >= b);
print(a === b);

const w = build('\u4e2d', 70);
const w2 = build('\u4e2d', 70);
print(w === w2);
print(w < w2 + 'a');
print(w > a);
print(a < w);
print(w === w2 + '');

// A first difference late in a long string, across the read chunk.
function late(n) {
  const x = build('q', n) + 'a';
  const y = build('q', n) + 'b';
  print(n + ': ' + (x < y) + ' ' + (x > y) + ' ' + (x === y) + ' ' + (x + '' === x));
}
late(1);
late(12);
late(13);
late(63);
late(64);
late(65);
late(66);
late(127);
late(128);
late(129);

// A proper prefix is less; the empty string is less than anything else.
print(a < a + 'a');
print(a + 'a' > a);
print('' < a);
print('' === build('x', 0));

// Code-unit order, not code-point order.
print('\ud83d\ude00' < '\ufffd');
print('\u00ff' < '\u0100');
print('\u00ff' > '\u00fe');

// One-byte text against two-byte text.
const latin = build('z', 20);
const mixed = latin + '\u4e2d';
print(latin + '\u4e2d' === mixed);
print(latin < mixed);
