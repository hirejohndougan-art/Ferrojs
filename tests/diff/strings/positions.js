// Position and length arguments go through ToIntegerOrInfinity (or ToLength
// / ToUint32) and are then clamped. Covers NaN, -0, fractions, Infinity,
// huge values, strings and objects as positions, and undefined vs missing.
var s = 'abcdef';
var ps = [undefined, null, NaN, -0, 0.9, -0.9, 2.5, -2.5, 3, -3, 6, 7, -7, Infinity, -Infinity, 1e300, -1e300, '2', ' 4 ', '0x3', '', 'x', true, false, [5], [], {}];
function label(v) {
  if (typeof v === 'string') return JSON.stringify(v);
  if (v === 0 && 1 / v < 0) return '-0';
  if (Array.isArray(v)) return '[' + v.join(',') + ']';
  if (typeof v === 'object' && v !== null) return '{}';
  return String(v);
}
function row(name, f) {
  var out = [];
  for (var i = 0; i < ps.length; i++) {
    var r;
    try { r = f(ps[i]); } catch (e) { r = e.name; }
    if (typeof r === 'number' && r !== r) r = 'NaN';
    out.push(label(ps[i]) + '=' + r);
  }
  print(name + ': ' + out.join(' '));
}
row('charAt', function (p) { return s.charAt(p) || '_'; });
row('charCodeAt', function (p) { return s.charCodeAt(p); });
row('codePointAt', function (p) { var c = s.codePointAt(p); return c === undefined ? 'u' : c; });
row('at', function (p) { var c = s.at(p); return c === undefined ? 'u' : c; });
row('slice(p)', function (p) { return '[' + s.slice(p) + ']'; });
row('slice(1,p)', function (p) { return '[' + s.slice(1, p) + ']'; });
row('substring(p)', function (p) { return '[' + s.substring(p) + ']'; });
row('substring(4,p)', function (p) { return '[' + s.substring(4, p) + ']'; });
row('substr(p)', function (p) { return '[' + s.substr(p) + ']'; });
row('substr(1,p)', function (p) { return '[' + s.substr(1, p) + ']'; });
row('indexOf', function (p) { return 'abcabc'.indexOf('c', p); });
row('indexOf empty', function (p) { return 'abc'.indexOf('', p); });
row('lastIndexOf', function (p) { return 'abcabc'.lastIndexOf('c', p); });
row('lastIndexOf empty', function (p) { return 'abc'.lastIndexOf('', p); });
row('includes', function (p) { return 'abcabc'.includes('ca', p); });
row('startsWith', function (p) { return 'abcabc'.startsWith('ab', p); });
row('endsWith', function (p) { return 'abcabc'.endsWith('bc', p); });
row('padStart', function (p) { return '[' + 'ab'.padStart(p, '.') + ']'; });
row('padEnd', function (p) { return '[' + 'ab'.padEnd(p, '.') + ']'; });
row('repeat', function (p) { var r = 'ab'.repeat(p); return r.length > 20 ? 'long' : '[' + r + ']'; });
row('split limit', function (p) { return 'a,b,c,d'.split(',', p).join('|') || '_'; });

// Missing and undefined arguments behave the same; an explicit undefined
// end means "to the end".
print([s.slice(2, undefined), s.substring(2, undefined), s.substr(2, undefined), s.slice(), s.substring(), s.substr()].join('|'));
print([s.indexOf(), 'undefined'.indexOf(), 'xundefined'.lastIndexOf(), s.includes(), 'undefined'.startsWith(), s.endsWith()].join('|'));
print([s.charAt(), s.charCodeAt(), s.codePointAt(), s.at(), s.padStart(), s.padEnd(8), s.repeat()].map(function (v) { return v === '' ? '_' : v; }).join('|'));

// lastIndexOf: a NaN position means search from the end; others clamp.
print(['aXbXc'.lastIndexOf('X', NaN), 'aXbXc'.lastIndexOf('X', 'z'), 'aXbXc'.lastIndexOf('X', 2), 'aXbXc'.lastIndexOf('X', -5), 'aXbXc'.lastIndexOf('a', -5), 'aXbXc'.lastIndexOf('Xc', 3)].join(' '));
// Searching for a longer string, or past the end.
print(['ab'.indexOf('abc'), 'ab'.lastIndexOf('abc'), 'ab'.includes('abc'), 'ab'.startsWith('abc'), 'ab'.endsWith('abc'), 'ab'.startsWith('', 9), 'ab'.endsWith('', -9), 'ab'.indexOf('b', 1.9999)].join(' '));
// Length limits: padding past the maximum string length throws a RangeError,
// a zero-length filler returns the string unchanged.
try { 'a'.padStart(Infinity, 'xy'); print('no throw'); } catch (e) { print('padStart inf: ' + e.name); }
print('[' + 'a'.padStart(Infinity, '') + '] [' + 'a'.padEnd(1e300, '') + ']');
try { 'abc'.repeat(2 ** 31); } catch (e) { print('repeat huge: ' + e.name); }
print('[' + ''.repeat(2 ** 40) + '] [' + 'x'.repeat(-0) + '] [' + 'x'.repeat(NaN) + '] [' + 'x'.repeat(0.9) + ']');
try { 'x'.repeat(-0.5); print('repeat -0.5 ok'); } catch (e) { print('repeat -0.5: ' + e.name); }
try { 'x'.repeat(-1); } catch (e) { print('repeat -1: ' + e.name); }
// Split limits are ToUint32: negative numbers wrap around.
print(['a,b,c'.split(',', -1).length, 'a,b,c'.split(',', 2 ** 32).length, 'a,b,c'.split(',', 2 ** 32 + 2).length, 'a,b,c'.split(',', -(2 ** 32) + 1).length, 'a,b,c'.split(',', 4294967295).length].join(' '));
// String.fromCharCode wraps with ToUint16.
print([String.fromCharCode(65 + 65536), String.fromCharCode(-65535), String.fromCharCode('66', 67.9, NaN).length, String.fromCharCode().length, String.fromCharCode(0x10041).charCodeAt(0)].join(' '));
var bad = [-1, 0x110000, 1.5, NaN, Infinity, '1e1', 'x', undefined, null, true];
var codes = [];
for (var i = 0; i < bad.length; i++) {
  try { codes.push(String.fromCodePoint(bad[i]).codePointAt(0)); } catch (e) { codes.push(e.name); }
}
print(codes.join(' '));
