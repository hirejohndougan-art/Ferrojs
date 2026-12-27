// split, the padding methods, repeat, concat and the trim family: separator
// conversion, limits, filler truncation, and every whitespace and line
// terminator that trim removes (and the ones it must keep).
function show(a) { return a.length + '<' + a.join('|') + '>'; }
print(show('a,b'.split(undefined)) + ' ' + show('anullb'.split(null)) + ' ' + show('a1b1c'.split(1)) + ' ' + show('atrueb'.split(true)));
print(show(''.split()) + ' ' + show(''.split('')) + ' ' + show(''.split('a')) + ' ' + show('abc'.split('abc')) + ' ' + show('abc'.split('abcd')));
print(show('aaa'.split('a')) + ' ' + show('aaa'.split('aa')) + ' ' + show(',,'.split(',')) + ' ' + show('abc'.split('', 2)) + ' ' + show('abc'.split('', 0)));
print(show('a b  c'.split(' ')) + ' ' + show('x--y--'.split('--')) + ' ' + show('one'.split('', 10)));
// The limit is converted before the separator (step order after this).
var order = [];
'a-b'.split({ toString: function () { order.push('sep'); return '-'; } },
            { valueOf: function () { order.push('limit'); return 9; } });
print('split order: ' + order.join(','));
// With limit 0 the separator is still converted.
var conv = 0;
'abc'.split({ toString: function () { conv++; return 'b'; } }, 0);
print('limit 0 converted sep: ' + conv);
// A separator object with Symbol.split takes over; undefined/null means no hook.
var hook = {};
hook[Symbol.split] = function (str, lim) { return [typeof str, str, lim]; };
print('ab'.split(hook, 7).join(',') + ' ' + show('a[object Object]b'.split({})));
var noHook = { toString: function () { return 'x'; } };
noHook[Symbol.split] = undefined;
print(show('axb'.split(noHook)));
noHook[Symbol.split] = null;
print(show('axbx'.split(noHook)));
var notCallable = {};
notCallable[Symbol.split] = 5;
try { 'ab'.split(notCallable); } catch (e) { print('split hook 5: ' + e.name); }
// (Whether a primitive separator's @@split is looked up differs between
// ES2025 and the current draft, so it is left to Test262.)

// padStart/padEnd: the filler repeats and is cut to fit.
print(['abc'.padStart(10, '123'), 'abc'.padEnd(10, '123'), 'abc'.padStart(4, 'xyz'), 'abc'.padEnd(4, 'xyz'), 'abc'.padStart(6, 1), 'abc'.padEnd(6, null), 'abc'.padEnd(5, undefined) + '|'].join(' '));
print(['abc'.padStart(3, '-'), 'abc'.padStart(-1, '-'), 'abc'.padStart(5, ''), ''.padStart(3, 'ab'), ''.padEnd(0, 'ab') + '|'].join(' '));
var fillCalls = 0;
'abc'.padStart(2, { toString: function () { fillCalls++; return '!'; } });
'abc'.padStart(5, { toString: function () { fillCalls += 10; return '!'; } });
print('filler converted: ' + fillCalls);
print('x'.repeat(5) + ' ' + 'ab'.repeat('2') + ' ' + 'ab'.repeat(2.9) + ' ' + 'ab'.repeat([3]) + ' [' + 'ab'.repeat(null) + ']');
print(''.concat() + '|' + 'a'.concat([1, 2], { toString: function () { return 'o'; } }, -0, 1e21) + '|' + String.prototype.concat.length);

// Trimming: whitespace (WhiteSpace) and line terminators (LineTerminator).
var ws = ['\u0009', '\u000B', '\u000C', '\u0020', '\u00A0', '\uFEFF', '\u1680', '\u2000', '\u2001',
  '\u2002', '\u2003', '\u2004', '\u2005', '\u2006', '\u2007', '\u2008', '\u2009', '\u200A', '\u202F',
  '\u205F', '\u3000', '\u000A', '\u000D', '\u2028', '\u2029'];
var kept = ['\u180E', '\u200B', '\u200C', '\u200D', '\u2060', '\u0085', '\u0000', '\u001C', '\u001F'];
var removed = [];
for (var i = 0; i < ws.length; i++) removed.push((ws[i] + 'x' + ws[i]).trim() === 'x' ? 1 : 0);
print('trimmed: ' + removed.join(''));
var stays = [];
for (var j = 0; j < kept.length; j++) stays.push((kept[j] + 'x').trim().length);
print('kept: ' + stays.join(''));
var all = ws.join('');
print([(all + 'mid dle' + all).trim(), '[' + (all + 'x' + all).trimStart().length + ']', '[' + (all + 'x' + all).trimEnd().length + ']', '[' + all.trim() + ']', ws.length].join(' '));
print(['  a  '.trimStart(), '|', '  a  '.trimEnd(), '|', String.prototype.trimStart.name, String.prototype.trimEnd.name, String.prototype.trimLeft === String.prototype.trimStart, String.prototype.trimRight === String.prototype.trimEnd].join(''));
// The same whitespace set drives Number parsing and parseInt/parseFloat.
print([Number(all + '12' + all), parseInt(all + '42'), parseFloat(all + '1.5'), Number('\u180E1'), Number('\u200B1'), Number(all)].join(' '));
