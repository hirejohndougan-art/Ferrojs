// Strict and loose equality and the relational operators across primitive
// types (ECMA-262 IsStrictlyEqual, IsLooselyEqual, IsLessThan). Written
// without array literals so it runs before task 1.12b.

// The operand table, as an object indexed 0..n-1.
const v = {
  0: undefined,
  1: null,
  2: true,
  3: false,
  4: 0,
  5: -0,
  6: 1,
  7: NaN,
  8: Infinity,
  9: -Infinity,
  10: '',
  11: '0',
  12: '1',
  13: ' 1 ',
  14: 'abc',
  15: '\t\n',
  16: '1e0',
  17: '0x1',
  18: 'Infinity',
};
const n = 19;

// One row of 0/1 flags per left operand, for == and === separately.
for (let i = 0; i < n; i++) {
  let loose = '';
  let strict = '';
  for (let j = 0; j < n; j++) {
    loose += v[i] == v[j] ? '1' : '0';
    strict += v[i] === v[j] ? '1' : '0';
  }
  print(i + ' == ' + loose);
  print(i + ' === ' + strict);
}

// != and !== are the negations; == and === are symmetric.
let ok = true;
for (let i = 0; i < n; i++) {
  for (let j = 0; j < n; j++) {
    if ((v[i] != v[j]) !== !(v[i] == v[j])) ok = false;
    if ((v[i] !== v[j]) !== !(v[i] === v[j])) ok = false;
    if (v[i] == v[j] !== (v[j] == v[i])) ok = false;
    if (v[i] === v[j] !== (v[j] === v[i])) ok = false;
  }
}
print('negation and symmetry ' + ok);

// Relational comparisons for every pair: one row of four flags per pair
// is too long, so print a checksum string per left operand.
for (let i = 0; i < n; i++) {
  let row = '';
  for (let j = 0; j < n; j++) {
    const a = v[i];
    const b = v[j];
    row += (a < b ? 1 : 0) + (a <= b ? 2 : 0) + (a > b ? 4 : 0) + (a >= b ? 8 : 0);
    row += ' ';
  }
  print(i + ' rel ' + row);
}

// String order is by UTF-16 code units, not by locale.
function cmp(a, b) {
  return (a < b ? '<' : '') + (a > b ? '>' : '') + (a == b ? '=' : '');
}
print(
  cmp('a', 'b') +
    cmp('Z', 'a') +
    cmp('abc', 'abcd') +
    cmp('10', '9') +
    cmp('\u00e9', 'z') +
    cmp('\u2603', '\uff01') +
    cmp('', '') +
    cmp('A', 'a')
);
print(cmp('10', 9) + cmp(10, '9') + cmp('', 0) + cmp(null, 0) + cmp(undefined, 0));
print(cmp(true, false) + cmp('x', 1) + cmp(-0, 0) + cmp(-Infinity, -1e308));

// Objects compare by identity, with each other and with null/undefined.
const o = {};
const p = {};
print(
  (o == o) + ' ' + (o === o) + ' ' + (o == p) + ' ' + (o == null) + ' ' + (o == undefined)
);
print((null == undefined) + ' ' + (null === undefined) + ' ' + (null == false));
print((NaN == NaN) + ' ' + (NaN != NaN) + ' ' + (0 == -0) + ' ' + (1 / 0 === 1 / -0));

// Functions are objects too.
function f() {}
const g = f;
print((f == g) + ' ' + (f === g) + ' ' + (f == function () {}));
