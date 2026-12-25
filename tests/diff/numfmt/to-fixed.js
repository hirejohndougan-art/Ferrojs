// Number.prototype.toFixed (ECMA-262 21.1.3.3) over a deterministic sweep
// of values: decimal and exact binary ties, large and tiny magnitudes,
// every fraction-digit count, and argument coercion. Node is the oracle.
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

// Decimal values whose digit just past f is a 5 in the source text (the
// double is a little above or below, so the rounding goes either way).
for (var i = 0; i < 400; i++) {
  var k = 1 + below(8);
  var x = signed((below(1000000) * 10 + 5) / pow10(k));
  emit(x.toFixed(k - 1 > 0 ? k - 1 : 0));
  emit(x.toFixed(below(21)));
}
flush();

// Exact binary ties: n / 2^j is a double, so the digit past f is an exact
// 5 and the spec's "pick the larger n" decides.
for (var i = 0; i < 300; i++) {
  var j = 1 + below(14);
  var x = signed((2 * below(100000) + 1) / pow2(j));
  emit(x.toFixed(j - 1));
  emit(x.toFixed(j));
  emit(x.toFixed(below(30)));
}
flush();

// Large magnitudes up to and past 1e21 (where toFixed falls back to
// ToString).
for (var i = 0; i < 200; i++) {
  var x = signed((1 + below(999999)) * pow10(below(22)));
  emit(x.toFixed(below(4)));
}
flush();

// Tiny magnitudes with many fraction digits, down to subnormals.
for (var i = 0; i < 300; i++) {
  var x = signed((1 + below(999999)) / pow10(below(330)));
  emit(x.toFixed(below(101)));
}
flush();

// Fixed values, every digit count.
var fixed = [0, -0, 1, -1, 0.5, 1.5, 2.5, -2.5, 0.05, 0.005, 1.005, 1.45,
  8.345, 8.335, 10.235, 1e-10, 123.456, 999.9995, 0.1, 0.7, 4.35, 1e20,
  9.5e20, 999999999999999999999, 1e21, 2 ** 53, 2 ** 53 + 2, 5e-324,
  1.7976931348623157e308, 0.1 + 0.2, 1 / 3, NaN, Infinity, -Infinity];
for (var a = 0; a < fixed.length; a++) {
  var line = [];
  for (var f = 0; f <= 100; f += (f < 25 ? 1 : 25)) line.push(fixed[a].toFixed(f));
  print(line.join(' '));
}

// The fraction-digit argument goes through ToIntegerOrInfinity.
print((1.25).toFixed() + ' ' + (1.25).toFixed(undefined) + ' ' + (1.25).toFixed(null) +
  ' ' + (1.25).toFixed('1') + ' ' + (1.25).toFixed(1.9) + ' ' + (1.25).toFixed(NaN) +
  ' ' + (1.25).toFixed(-0.9) + ' ' + (1.25).toFixed(true) + ' ' + (1.25).toFixed('  2 '));
print(new Number(2.345).toFixed(2) + ' ' + Number.prototype.toFixed.call(7, 1) +
  ' ' + (1.25).toFixed({ valueOf: function () { return 3; } }));
var bad = [101, -1, Infinity, -Infinity, 1000, '101'];
for (var b = 0; b < bad.length; b++) {
  try {
    print((1).toFixed(bad[b]));
  } catch (e) {
    print('toFixed(' + String(bad[b]) + '): ' + e.name);
  }
}
// The range check comes after the argument is converted, and before the
// NaN/Infinity check on the value.
try { NaN.toFixed(101); } catch (e) { print('NaN.toFixed(101): ' + e.name); }
print(NaN.toFixed(100) + ' ' + Infinity.toFixed(100));
var thisValues = ['1', true, null, undefined, {}];
for (var t = 0; t < thisValues.length; t++) {
  try {
    print(Number.prototype.toFixed.call(thisValues[t], 1));
  } catch (e) {
    print('this ' + String(thisValues[t]) + ': ' + e.name);
  }
}
var order = [];
try {
  Number.prototype.toFixed.call('x', { valueOf: function () { order.push('arg'); return 1; } });
} catch (e) {
  order.push(e.name);
}
print(order.join(','));
