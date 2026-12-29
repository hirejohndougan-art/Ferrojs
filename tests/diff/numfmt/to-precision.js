// Number.prototype.toPrecision (ECMA-262 21.1.3.5) over a deterministic
// sweep: every magnitude and precision, the switch between fixed and
// exponential notation, ties, and argument coercion. Node is the oracle.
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

for (var i = 0; i < 600; i++) {
  var x = anyMagnitude();
  emit(x.toPrecision(1 + below(21)));
  emit(x.toPrecision(1 + below(100)));
}
flush();

// Around the notation switch: e < -6 or e >= p.
for (var i = 0; i < 300; i++) {
  var e = below(30) - 10;
  var m = 1 + below(999999);
  var x = signed(e < 0 ? m / pow10(-e) : m * pow10(e));
  emit(x.toPrecision(1 + below(12)));
}
flush();

// Ties, decimal and binary.
for (var i = 0; i < 300; i++) {
  var k = 1 + below(7);
  var n = below(100000) * 10 + 5;
  var d = n / pow10(k);
  emit(d.toPrecision(String(n).length - 1));
  var j = 1 + below(12);
  var b = (2 * below(10000) + 1) / pow2(j);
  emit(b.toPrecision(1 + below(8)));
}
flush();

var fixed = [0, -0, 1, -1, 5, 99.99, 9.5, 0.5, 1.25, 1.35, 123456, 0.000123,
  0.000001, 0.0000001, 1e21, 2 ** 53, 5e-324, 1.7976931348623157e308,
  0.1 + 0.2, 1 / 3, NaN, Infinity, -Infinity];
for (var a = 0; a < fixed.length; a++) {
  var line = [fixed[a].toPrecision()];
  for (var p = 1; p <= 100; p += (p < 22 ? 1 : 26)) line.push(fixed[a].toPrecision(p));
  print(line.join(' '));
}

print((1.25).toPrecision(undefined) + ' ' + (1.25).toPrecision('2') +
  ' ' + (1.25).toPrecision(2.9) + ' ' + (1.25).toPrecision(true));
var bad = [0, 101, -1, Infinity, null, NaN];
for (var b = 0; b < bad.length; b++) {
  try {
    print((1).toPrecision(bad[b]));
  } catch (e) {
    print('toPrecision(' + String(bad[b]) + '): ' + e.name);
  }
}
print(NaN.toPrecision(0) + ' ' + Infinity.toPrecision(1000));
try {
  Number.prototype.toPrecision.call({}, 1);
} catch (e) {
  print('this object: ' + e.name);
}
