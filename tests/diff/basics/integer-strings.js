// Integer Numbers converted to strings: the integer fast path of
// Number::toString (below 2^53) and the general algorithm just past it.
var lim = 9007199254740992; // 2^53
var vals = [0, -0, 1, -1, 7, 10, 99, 100, 255, 256, 65535, 65536,
  2147483647, 2147483648, -2147483648, -2147483649, 4294967295, 4294967296,
  1e15, 1e15 + 1, 123456789012345, lim - 1, -(lim - 1), lim - 2,
  lim, -lim, lim + 2, lim * 2, lim * 1024, 1e20, 1e21, -1e21, 2 ** 60, 2 ** 64];
var out = [];
for (var i = 0; i < vals.length; i++) out.push(String(vals[i]));
print(out.join(' '));
out = [];
for (var i = 0; i < vals.length; i++) out.push('' + vals[i] + '|' + (vals[i] + '').length);
print(out.join(' '));
// Powers of ten and two, with their neighbours, up to and past 2^53.
out = [];
for (var p = 1; p < 1e17; p *= 10) out.push(String(p - 1) + ',' + String(p) + ',' + String(p + 1));
print(out.join(' '));
out = [];
for (var e = 40; e <= 56; e++) out.push(String(2 ** e) + ',' + String(-(2 ** e) + 1));
print(out.join(' '));
// Integers next to fractions and in other conversions.
print([1.5, -2.5, 1e-7, 0.1, 100.25, 1 / 3, -1e-7].join(' '));
print(JSON.stringify([lim - 1, -5, 0, -0, 1e21]));
print([3, 30, 300].toString() + ' ' + (12345).toString() + ' ' + `${-42}`);
// Integer-named properties: keys built from numbers, then read back.
var o = {};
for (var i = 0; i < 20; i++) o['k' + i * 37] = i;
o[lim - 1] = 'big'; o[-3] = 'neg'; o[1e21] = 'exp';
print(Object.keys(o).join(','));
print(o['k' + 19 * 37] + ' ' + o['9007199254740991'] + ' ' + o['-3'] + ' ' + o['1e+21']);
var a = [];
for (var i = 0; i < 12; i++) a[i] = i * i;
print(a.join('-') + ' ' + a[String(11)] + ' ' + ('7' in a) + ' ' + a.indexOf(100));
