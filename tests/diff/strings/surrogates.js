// Strings are sequences of UTF-16 code units. Methods index code units, so
// they can split a surrogate pair; codePointAt, fromCodePoint, the string
// iterator and the well-formed checks work on code points.
function hex(str) {
  var out = [];
  for (var i = 0; i < str.length; i++) out.push(str.charCodeAt(i).toString(16));
  return out.join('.');
}
var LEAD_D83D = String.fromCharCode(0xD83D), TRAIL_DE00 = String.fromCharCode(0xDE00);
var face = '\uD83D\uDE00'; // U+1F600
var s = 'a' + face + 'b' + face;
print(s.length + ' ' + hex(s) + ' ' + [...s].length + ' ' + [...s].map(hex).join(','));
print([s.charAt(1), s.charAt(2), s.at(-1), s.at(-2), s.slice(1, 2), s.slice(2, 4), s.substring(3, 4)].map(hex).join(' '));
print([s.codePointAt(0), s.codePointAt(1), s.codePointAt(2), s.codePointAt(4), s.codePointAt(5)].map(function (c) { return c.toString(16); }).join(' '));
print([s.indexOf(face), s.lastIndexOf(face), s.indexOf(TRAIL_DE00), s.lastIndexOf(LEAD_D83D), s.includes(TRAIL_DE00 + 'b'), s.startsWith(LEAD_D83D, 1), s.endsWith(TRAIL_DE00)].join(' '));
// Splitting by the empty string splits code units, not code points.
print(s.split('').map(hex).join(',') + ' / ' + s.split(face).map(hex).join(',') + ' / ' + s.split(LEAD_D83D).map(hex).join(','));
// Padding and repeating can cut a pair in half.
print(hex('x'.padStart(3, face)) + ' ' + hex('x'.padEnd(4, face)) + ' ' + hex(face.repeat(2).slice(1, 3)));
// Case mapping leaves surrogates alone and maps supplementary letters.
var deseret = '\uD801\uDC00'; // U+10400 DESERET CAPITAL LETTER LONG I
print(hex(deseret.toLowerCase()) + ' ' + hex(deseret.toLowerCase().toUpperCase()) + ' ' + hex((String.fromCharCode(0xD801) + 'A').toLowerCase()) + ' ' + hex(face.toUpperCase()));
// Lone surrogates: well-formedness and replacement.
var lead = String.fromCharCode(0xD800), trail = String.fromCharCode(0xDC00);
var cases = [lead, trail, trail + lead, lead + trail, 'a' + lead, trail + 'a', lead + lead + trail, '', 'plain'];
var wf = [];
for (var i = 0; i < cases.length; i++) wf.push(cases[i].isWellFormed() + ':' + hex(cases[i].toWellFormed()));
print(wf.join(' '));
print((trail + lead).toWellFormed() === '\uFFFD\uFFFD' ? 'two replacements' : 'wrong');
// codePointAt on a lone lead at the end, and on a trail.
print([lead.codePointAt(0), ('a' + lead).codePointAt(1), (trail + lead).codePointAt(0), (lead + 'x').codePointAt(0)].map(function (c) { return c.toString(16); }).join(' '));
// fromCodePoint builds pairs; fromCharCode can build them too.
print([String.fromCodePoint(0x1F600) === face, String.fromCharCode(0xD83D, 0xDE00) === face, String.fromCodePoint(0xFFFF, 0x10000, 0x10FFFF).length, hex(String.fromCodePoint(0x10FFFF))].join(' '));
// Comparison is by code unit, so a pair sorts below U+FFFF.
print([face < '\uFFFF', face > '\uD7FF', '\uE000' > face, [face, '\uFFFF', 'z', '\uE000'].sort().map(hex).join(',')].join(' '));
// Spread pairs a lead with the following trail only.
print([...(lead + face + trail + 'z')].map(hex).join(','));
// Property keys built from surrogates stay distinct.
var o = {};
o[lead] = 1; o[trail] = 2; o[face] = 3; o[lead + trail] = 4;
print(Object.keys(o).map(hex).join(',') + ' ' + o[face]);
// Escapes in literals produce the same code units.
print(['\u{1F600}' === face, '\u{0041}' === 'A', '\uD83D\uDE00'.length, '\u{10FFFF}'.length, JSON.stringify(lead), JSON.stringify(face).length].join(' '));
