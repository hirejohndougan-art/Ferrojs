// Number::toString (ECMA-262 6.1.6.1.20) through String(): shortest
// round-trip digits, the switch to exponent form at 1e21 and 1e-7, signed
// zero, and arithmetic results whose last digit is easy to get wrong.
// Written without array literals so it runs before task 1.12b.

const nums = {
  0: 0,
  1: -0,
  2: 1,
  3: -1,
  4: 0.1,
  5: 0.2,
  6: 0.1 + 0.2,
  7: 1 / 3,
  8: 2 / 3,
  9: -1 / 3,
  10: 100,
  11: 123456789,
  12: 1e20,
  13: 1e21,
  14: 123e19,
  15: 1.5e21,
  16: 1e-6,
  17: 1e-7,
  18: 1.5e-7,
  19: 0.000001234,
  20: 0.0000001234,
  21: 2 ** 53,
  22: 2 ** 53 + 1,
  23: -(2 ** 53),
  24: 2 ** 64,
  25: 2 ** -1074,
  26: 1.7976931348623157e308,
  27: -1.7976931348623157e308,
  28: 2 ** -52,
  29: 1 / 0,
  30: -1 / 0,
  31: 0 / 0,
  32: 4.35,
  33: 0.000035,
  34: 9007199254740993,
  35: 123.456,
  36: -987.654e-10,
  37: 1e100,
  38: 1.2e-100,
  39: 999999999999999999999,
  40: 0.1 * 3,
  41: 1e21 - 65536,
  42: 2 ** 31,
  43: -(2 ** 31),
  44: 2 ** 32 - 1,
  45: 5e-7,
  46: 4.9e-324,
  47: 1.0000000000000002,
};
const count = 48;
for (let i = 0; i < count; i++) print(i + ' ' + String(nums[i]));

// Template literals and concatenation use the same conversion.
print(`${0.1 * 3} ${1e21 + 1} ${-0} ${2 ** 70}`);
print('' + 1e-7 + ' ' + 25e-8 + ' ' + -1e-7);

// Results of float arithmetic.
print(0.5 + 0.5 + ' ' + 3 * 1.1 + ' ' + 10 / 4 + ' ' + (7 % 2.5) + ' ' + (-7 % 2.5) + ' ' + 2 ** 0.5);
print(-5 % 5 + ' ' + 1 / (-5 % 5) + ' ' + (5.5 % -2) + ' ' + (Infinity % 2) + ' ' + (2 % Infinity));

// Strings back to numbers round-trip through unary plus.
let ok = true;
for (let i = 0; i < count; i++) {
  const n = nums[i];
  const back = +String(n);
  if (!(back === n || (back !== back && n !== n))) ok = false;
  if (n === 0 && 1 / n !== 1 / back && String(n) !== '0') ok = false;
}
print('round trip ' + ok);
