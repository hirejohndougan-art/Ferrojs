// String.prototype.lastIndexOf (§22.1.3.11) on primitive strings and
// String objects: positions near and far from the end, long and short
// needles, conversion order, and backward scans in a loop.
function scan(s, needle) {
  var out = [];
  var i = s.lastIndexOf(needle);
  while (i >= 0) {
    out.push(i);
    if (i === 0) break;
    i = s.lastIndexOf(needle, i - 1);
  }
  return out.join(',');
}
var long = '';
for (var k = 0; k < 300; k++) long += k % 37 === 0 ? 'needle' : 'ab';
print(scan(long, 'needle'));
print(scan(long, 'ab').length);
print(scan(long, 'b' + 'a').split(',').slice(0, 5).join(','));
print(scan('aaaaaaaaaa', 'aa'));
// A match only far before the last window of 64 candidates.
var far = 'xyzxyz' + 'q'.repeat(200);
print([far.lastIndexOf('xyz'), far.lastIndexOf('xyzxy'), far.lastIndexOf('zx'), far.lastIndexOf('xyzq'), far.lastIndexOf('qx')].join(' '));
print([far.lastIndexOf('xyzxyz', 100), far.lastIndexOf('yzxyz', 1), far.lastIndexOf('yzxyz', 0), far.lastIndexOf('q'.repeat(200)), far.lastIndexOf('q'.repeat(201))].join(' '));
// Positions: NaN, Infinity, negatives, fractions, objects.
var s = 'abcabcabc';
print([s.lastIndexOf('abc', Infinity), s.lastIndexOf('abc', -Infinity), s.lastIndexOf('abc', 5.9), s.lastIndexOf('c', -0.5), s.lastIndexOf('a', -0.5), s.lastIndexOf('', 100), s.lastIndexOf('', -3), s.lastIndexOf('', 4.5)].join(' '));
var log = [];
var needle = { toString: function () { log.push('needle'); return 'b'; } };
var pos = { valueOf: function () { log.push('pos'); return 4; } };
print(s.lastIndexOf(needle, pos) + ' ' + log.join());
// String objects and other receivers go through ToString.
print([new String(long).lastIndexOf('needle'), String.prototype.lastIndexOf.call(1234512345, 45), String.prototype.lastIndexOf.call(true, 'u')].join(' '));
// A rope built with += is searched from the end.
var rope = '';
for (var r = 0; r < 100; r++) rope += 'r' + r;
print([rope.lastIndexOf('r9'), rope.lastIndexOf('r50'), rope.lastIndexOf('r0'), rope.lastIndexOf('r100')].join(' '));
try {
  String.prototype.lastIndexOf.call(null, 'a');
} catch (e) {
  print(e.constructor === TypeError);
}
