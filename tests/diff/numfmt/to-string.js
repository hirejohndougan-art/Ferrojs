// Number::toString (ECMA-262 6.1.6.1.20) through String(), and
// Number.prototype.toString with every radix, over a deterministic sweep
// of magnitudes, binary fractions and integers near 2^53. Node is the
// oracle; for radix 10 the result is fully specified, for other radixes
// FerroJS follows the same shortest-digits approach as V8.
// Shared value generator, pasted into each file (files must be standalone).
var seed = 20261225;
function next() {
  // Park-Miller: every product stays below 2^53, so it is exact everywhere.
  seed = (seed * 48271) % 2147483647;
  return seed;
}
function below(n) {
  return next() % n;
}
function pow10(k) {
  // Parsed, not computed: string-to-number is correctly rounded in every
  // engine, while `10 ** k` goes through each engine's own pow.
  return Number('1e' + k);
}
function pow2(k) {
  var p = 1;
  if (k >= 0) {
    for (var i = 0; i < k; i++) p = p * 2;
  } else {
    for (var j = 0; j > k; j--) p = p / 2;
  }
  return p;
}
function signed(x) {
  return below(4) === 0 ? -x : x;
}

var out = [];
function emit(s) {
  out.push(s);
  if (out.length === 8) {
    print(out.join(' '));
    out = [];
  }
}
function flush() {
  if (out.length > 0) print(out.join(' '));
  out = [];
}
// A value anywhere in the double range, subnormals included.
function anyMagnitude() {
  var m = 1 + below(99999999);
  var e = below(632) - 324;
  return signed(e < 0 ? m / pow10(-e) : m * pow10(e));
}

// Radix 10: shortest round-trip digits.
for (var i = 0; i < 800; i++) {
  emit(String(anyMagnitude()));
}
flush();
// Exact ties between two shortest candidates (Note 2 of 6.1.6.1.20: the
// even one), from odd multiples of 2^-p whose expansion has 17 or 18
// significant digits.
for (var i = 0; i < 300; i++) {
  var p = 40 + below(15);
  emit(String((2 * below(2147483647) + 1) / pow2(p)));
}
flush();
print(String(0.198383331298828125) + ' ' + (0.198383331298828125).toExponential() +
  ' ' + JSON.stringify(0.198383331298828125));
// Results of arithmetic, whose last digit is easy to get wrong.
for (var i = 0; i < 300; i++) {
  var a = (1 + below(9999)) / pow10(below(6));
  var b = (1 + below(9999)) / pow10(below(6));
  emit(String(a + b) + ',' + String(a * b) + ',' + String(a / b));
}
flush();

// Other radixes: integers (exact digits), and values with fractions.
for (var i = 0; i < 300; i++) {
  var r = 2 + below(35);
  var n = signed(below(2147483647) * (1 + below(4194304)));
  emit(r + ':' + n.toString(r));
}
flush();
for (var i = 0; i < 400; i++) {
  var r = 2 + below(35);
  var x = signed((1 + below(99999999)) / pow10(below(12)));
  emit(r + ':' + x.toString(r));
}
flush();
for (var i = 0; i < 200; i++) {
  var r = 2 + below(35);
  var j = 1 + below(40);
  var x = signed((2 * below(1000000) + 1) / pow2(j));
  emit(r + ':' + x.toString(r));
}
flush();
// Large values: the integer part past 2^53.
for (var i = 0; i < 150; i++) {
  var r = 2 + below(35);
  var x = signed((1 + below(99999)) * pow10(15 + below(60)));
  emit(r + ':' + x.toString(r));
}
flush();

var fixed = [0, -0, 1, -1, 0.5, 0.1, 0.3, 1 / 3, 255, 3.75, 2 ** 53 - 1, 2 ** 53,
  2 ** 53 + 2, 2 ** 64, 1e21, 5e-324, 1e-7, 0.000001, 1.7976931348623157e308,
  NaN, Infinity, -Infinity];
for (var a = 0; a < fixed.length; a++) {
  var line = [];
  for (var r = 2; r <= 36; r++) line.push(fixed[a].toString(r));
  print(line.join(' '));
}

print((255).toString() + ' ' + (255).toString(undefined) + ' ' + (255).toString('16') +
  ' ' + (255).toString(16.9) + ' ' + (255).toString(10) + ' ' + new Number(10).toString(2));
var bad = [1, 37, 0, -2, Infinity, NaN, null];
for (var b = 0; b < bad.length; b++) {
  try {
    print((10).toString(bad[b]));
  } catch (e) {
    print('toString(' + String(bad[b]) + '): ' + e.name);
  }
}
try {
  Number.prototype.toString.call('10', 2);
} catch (e) {
  print('this string: ' + e.name);
}
