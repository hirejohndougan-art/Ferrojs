// Math (task 1.13h). Only results that are exact in every libm: special
// values, integers and correctly rounded operations.
function z(x) {
  return x === 0 && 1 / x === -Infinity ? '-0' : String(x);
}
print(Math.max(1, 5, 3) + ' ' + Math.min() + ' ' + Math.max() + ' ' + Math.max(1, NaN, 3));
print(z(Math.max(-0, 0)) + ' ' + z(Math.min(0, -0)) + ' ' + z(Math.max(-0, -0)));
print(Math.floor(-1.5) + ' ' + Math.ceil(-1.5) + ' ' + Math.round(-1.5) + ' ' + Math.round(2.5));
print(z(Math.round(-0.5)) + ' ' + z(Math.round(-0.2)) + ' ' + Math.round(0.49999999999999994));
print(z(Math.ceil(-0.5)) + ' ' + z(Math.trunc(-0.9)) + ' ' + z(Math.floor(-0)));
print(Math.trunc(-4.7) + ' ' + Math.sign(-3) + ' ' + z(Math.sign(-0)) + ' ' + Math.abs(-7));
print(Math.sqrt(16) + ' ' + Math.cbrt(27) + ' ' + Math.hypot(3, 4) + ' ' + Math.hypot() + ' ' + Math.hypot(2, 3, 6));
print(Math.hypot(NaN, Infinity) + ' ' + Math.hypot(NaN, 1) + ' ' + z(Math.hypot(-0)));
print(Math.pow(2, 10) + ' ' + Math.pow(NaN, 0) + ' ' + Math.pow(1, Infinity) + ' ' + Math.pow(-1, -Infinity));
print(Math.imul(0xffffffff, 5) + ' ' + Math.imul(3, 4) + ' ' + Math.imul(0x7fffffff, 2));
print(Math.clz32(1) + ' ' + Math.clz32(0) + ' ' + Math.clz32(-1) + ' ' + Math.clz32(0.5));
print(Math.fround(5.5) + ' ' + Math.fround(5.05) + ' ' + Math.fround(2 ** 128));
print(Math.exp(0) + ' ' + Math.exp(-Infinity) + ' ' + Math.log(1) + ' ' + Math.log(0) + ' ' + Math.log(-1));
print(Math.log2(8) + ' ' + Math.log10(1000) + ' ' + Math.log1p(-1) + ' ' + Math.expm1(-Infinity));
print(Math.sin(0) + ' ' + Math.cos(0) + ' ' + Math.tan(Infinity) + ' ' + z(Math.atan(-0)));
print(Math.acosh(1) + ' ' + Math.acosh(0.5) + ' ' + z(Math.asinh(-0)) + ' ' + Math.atanh(-1) + ' ' + Math.atanh(2));
print(Math.atan2(0, -0) === Math.PI);
print(Math.tanh(Infinity) + ' ' + Math.cosh(-Infinity) + ' ' + Math.sinh(-Infinity));
print(Math.floor('7.9') + ' ' + Math.abs(null) + ' ' + Math.abs() + ' ' + Math.max(true, '2'));
print(Math.pow(2, 0.5) === Math.SQRT2);
print(Math.E + ' ' + Math.PI + ' ' + Math.LN2 + ' ' + Math.LN10);
print(Math.LOG2E + ' ' + Math.LOG10E + ' ' + Math.SQRT1_2 + ' ' + Math.SQRT2);
print(Math.max.length + ' ' + Math.hypot.length + ' ' + Math.random.length + ' ' + Math.abs.name);
var r = Math.random();
print(typeof r + ' ' + (r >= 0 && r < 1));
print(typeof Math + ' ' + (Math.PI = 3, Math.PI === 3));
try {
  new Math.abs(1);
} catch (e) {
  print(e.name);
}
try {
  Math();
} catch (e) {
  print(e.name);
}
