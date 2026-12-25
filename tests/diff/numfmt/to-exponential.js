// Number.prototype.toExponential (ECMA-262 21.1.3.2) over a deterministic
// sweep: every magnitude, exact and inexact ties, the shortest form with
// no argument, and argument coercion. Node is the oracle.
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
  emit(x.toExponential());
  emit(x.toExponential(below(21)));
  emit(x.toExponential(below(101)));
}
flush();

// Ties: a 5 just past the last kept digit, decimal (inexact) and binary
// (exact).
for (var i = 0; i < 300; i++) {
  var k = 1 + below(7);
  var d = (below(100000) * 10 + 5) / pow10(k);
  emit(d.toExponential(Math.max(0, String(Math.floor(d * pow10(k))).length - 2)));
  var j = 1 + below(12);
  var b = (2 * below(10000) + 1) / pow2(j);
  emit(b.toExponential(below(8)));
}
flush();

var fixed = [0, -0, 1, -1, 5, 25, 9.99, 9.5, 0.5, 1.25, 1.35, 123456, 0.00015,
  1e21, 1e-7, 2 ** 53, 5e-324, 2.2250738585072014e-308,
  1.7976931348623157e308, 0.1 + 0.2, 1 / 3, NaN, Infinity, -Infinity];
for (var a = 0; a < fixed.length; a++) {
  var line = [fixed[a].toExponential()];
  for (var f = 0; f <= 100; f += (f < 20 ? 1 : 20)) line.push(fixed[a].toExponential(f));
  print(line.join(' '));
}

print((1.25).toExponential(undefined) + ' ' + (1.25).toExponential(null) +
  ' ' + (1.25).toExponential('1') + ' ' + (1.25).toExponential(1.9) +
  ' ' + (1.25).toExponential(NaN) + ' ' + (1.25).toExponential(-0.5));
var bad = [101, -1, Infinity, -Infinity];
for (var b = 0; b < bad.length; b++) {
  try {
    print((1).toExponential(bad[b]));
  } catch (e) {
    print('toExponential(' + String(bad[b]) + '): ' + e.name);
  }
}
// Here the NaN/Infinity check comes before the range check (step 4-5
// before 6), unlike toFixed.
print(NaN.toExponential(1000) + ' ' + Infinity.toExponential(-5) + ' ' + (-Infinity).toExponential(101));
var order = [];
var x = NaN.toExponential({ valueOf: function () { order.push('arg'); return 500; } });
print(x + ' ' + order.join(','));
try {
  Number.prototype.toExponential.call('1', 1);
} catch (e) {
  print('this string: ' + e.name);
}
