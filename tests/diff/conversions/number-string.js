// ToNumber, ToString and ToBoolean on primitives (ECMA-262 7.1.4, 7.1.17,
// 7.1.2), through Number(), String(), unary plus and Boolean().
var strings = [
  '', ' ', '\t\n\v\f\r \u00a0\ufeff', '0', '-0', '+0', '00', '007', '1.', '.1', '.',
  '1e', '1e+', '1e-2', '1E3', '+1e3', '-1e-3', 'Infinity', '-Infinity', '+Infinity',
  'infinity', 'INFINITY', 'NaN', '0x1f', '0X1F', '-0x10', '0b101', '0B11', '0o17',
  '0O17', '0x', '0b2', '0o8', '1_000', '1,5', '12px', '  12  ', '\n42\n',
  '9007199254740993', '1e309', '-1e309', '5e-324', '2e-324', '0.1e1', '1.5e+2',
];
for (var i = 0; i < strings.length; i++) {
  var s = strings[i];
  var n = Number(s);
  print(JSON.stringify(s) + ' -> ' + (Object.is(n, -0) ? '-0' : String(n)) + ' ' + (+s === n || (n !== n && +s !== +s)));
}

// ToNumber of the other primitive types.
print([Number(undefined), Number(null), Number(true), Number(false)].join(' '));
try { Number(Symbol('s')); } catch (e) { print('Number(symbol): ' + e.name); }
try { +Symbol(); } catch (e) { print('+symbol: ' + e.name); }
try { Symbol() + ''; } catch (e) { print('symbol + "": ' + e.name); }
try { '' + Symbol(); } catch (e) { print('"" + symbol: ' + e.name); }
try { `${Symbol('t')}`; } catch (e) { print('template symbol: ' + e.name); }
print(String(Symbol('ok')));
print(String(Symbol()));
print(Symbol('desc').toString());

// ToString of numbers.
var nums = [0, -0, 1, -1, 0.1, 0.5, 1 / 3, 123456789, 1e21, 1e-7, 1.5e-7, 123e-20,
  2 ** 53, 2 ** 53 + 2, -1e21, 1e20, 0.000001, 0.0000001, NaN, Infinity, -Infinity,
  Number.MAX_VALUE, Number.MIN_VALUE, Number.EPSILON, 4.35, 0.1 + 0.2];
var out = [];
for (var j = 0; j < nums.length; j++) out.push(String(nums[j]));
print(out.join(' '));
print([String(true), String(false), String(null), String(undefined)].join(' '));
print([1, 2, 3] + '');
print([null, undefined, 1] + '');
print([[], [[]], [[], []]] + '|');

// ToBoolean.
var vals = [0, -0, NaN, '', ' ', '0', 'false', null, undefined, {}, [], 1, -1, Infinity, Symbol()];
var bools = [];
for (var k = 0; k < vals.length; k++) bools.push(Boolean(vals[k]) ? 'T' : 'F');
print(bools.join(''));
print(!!new Boolean(false));
print(!!new Number(0));
print(!!new String(''));

// Numeric conversions used by bitwise and shift operators: ToInt32/ToUint32.
var ints = [2 ** 32, 2 ** 32 + 1, 2 ** 31, -(2 ** 31) - 1, 1.9, -1.9, NaN, Infinity, -Infinity, '0x7fffffff', '1e10', -0];
var iout = [];
for (var m = 0; m < ints.length; m++) iout.push((ints[m] | 0) + '/' + (ints[m] >>> 0));
print(iout.join(' '));
print([1 << 32, 1 << 31, 1 << 33, -1 >>> 0, -1 >>> 31, -1 >> 31, 5 >> -1, 5 << '1'].join(' '));
