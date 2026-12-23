// String functions and String.prototype methods without RegExp (task
// 1.13e). No array literals: they come with 1.12b.
function show(a) {
  var out = '';
  for (var i = 0; i < a.length; i++) out = out + (i ? '|' : '') + a[i];
  return '<' + out + '>' + a.length;
}
var s = 'Hello, World';
print(s.charAt(0) + s.charAt(100) + '/' + s.charCodeAt(1) + '/' + s.charCodeAt(-1) + '/' + s.at(-1) + s.at(0) + s.at(99));
print('😀x'.codePointAt(0) + ' ' + '😀x'.codePointAt(1) + ' ' + '😀x'.codePointAt(2) + ' ' + '😀x'.codePointAt(5));
print(s.indexOf('o') + ' ' + s.indexOf('o', 5) + ' ' + s.indexOf('z') + ' ' + s.indexOf('') + ' ' + s.indexOf('', 99) + ' ' + s.lastIndexOf('o') + ' ' + s.lastIndexOf('o', 5) + ' ' + s.lastIndexOf(''));
print(s.slice(7) + '/' + s.slice(-5, -1) + '/' + s.slice(5, 2) + '/' + s.substring(5, 2) + '/' + s.substring(-3, 3) + '/' + s.substr(-5, 3) + '/' + s.substr(2));
print(show(s.split(', ')) + ' ' + show(s.split('')) + ' ' + show(s.split()) + ' ' + show(s.split('o', 2)) + ' ' + show(''.split('')) + ' ' + show(''.split('x')) + ' ' + show('a,,b,'.split(',')));
print('[' + '  \t x \n '.trim() + '][' + '  x  '.trimStart() + '][' + '  x  '.trimEnd() + ']' + (String.prototype.trimLeft === String.prototype.trimStart) + (String.prototype.trimRight.name));
print('ÀbÇ ß ﬁ'.toUpperCase() + ' ' + 'ÀBÇ İ'.toLowerCase() + ' ' + 'ΌΣΟΣ ΑΣ.'.toLowerCase() + ' ' + 'abc'.toLocaleUpperCase());
print('5'.padStart(3, '0') + ' ' + 'abc'.padEnd(6, '12') + ' ' + 'abc'.padStart(2) + ' [' + 'x'.padEnd(4) + '] ' + 'x'.padStart(5, ''));
print('ab'.repeat(3) + ' [' + 'ab'.repeat(0) + '] ' + ''.repeat(5).length);
try { 'a'.repeat(-1); } catch (e) { print('repeat: ' + e.name); }
try { 'a'.repeat(Infinity); } catch (e) { print('repeat inf: ' + e.name); }
print(s.includes('World') + ' ' + s.includes('world') + ' ' + s.startsWith('Hell') + ' ' + s.startsWith('World', 7) + ' ' + s.endsWith('World') + ' ' + s.endsWith('Hello', 5));
var re = {}; re[Symbol.match] = true;
try { 'a'.includes(re); } catch (e) { print('includes: ' + e.name); }
print('a'.concat('b', 1, null, undefined) + ' ' + String.fromCharCode(72, 105, 65536 + 33) + ' ' + String.fromCodePoint(128512, 65).length);
try { String.fromCodePoint(1.5); } catch (e) { print('fromCodePoint: ' + e.name); }
var lone = String.fromCharCode(0xD800);
print(('ab' + lone).isWellFormed() + ' ' + 'ab'.isWellFormed() + ' ' + ('a' + lone + 'b').toWellFormed().charCodeAt(1));
var sep = {}; sep[Symbol.split] = function (str, lim) { return 'custom ' + str + ' ' + lim; };
print('x-y'.split(sep, 3));
var obj = { toString: function () { return 'a-b-c'; } };
print(show('a-b'.split('-')));
print((5).toString().padStart(3, '*') + ' ' + 'abc'.at(-4) + ' ' + 'abc'.slice(1, Infinity) + ' ' + 'abcdef'.substring(NaN, 2));
print(String.prototype.slice.length + ' ' + String.prototype.padStart.length + ' ' + String.fromCharCode.length + ' ' + 'x'.split.name);
