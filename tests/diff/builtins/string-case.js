// String.prototype.toUpperCase / toLowerCase and their locale twins
// (task 1.13e, D-076): the full (special-casing) mappings, the
// Final_Sigma condition with Case_Ignorable characters, astral letters,
// lone surrogates and coercion of `this`. Only characters whose case
// mappings have been stable since Unicode 8, so FerroJS's Unicode
// version and Node's ICU agree.
function cps(s) {
  var out = '';
  for (var i = 0; i < s.length; i++) {
    var c = s.codePointAt(i);
    out = out + (i ? ' ' : '') + c.toString(16);
    if (c > 0xFFFF) i++;
  }
  return s.length + ':' + out;
}
function up(s) { return cps(s.toUpperCase()); }
function low(s) { return cps(s.toLowerCase()); }

// ASCII and Latin-1.
print('Hello, World! 123'.toUpperCase() + ' ' + 'Hello, World! 123'.toLowerCase());
print(up('\u00E0\u00FE\u00FF\u00B5\u00DF') + ' / ' + low('\u00C0\u00DE\u00D7\u00F7'));

// Special casing: one code unit maps to several.
print(up('\u00DF') + ' | ' + up('\u0149') + ' | ' + up('\u01F0') + ' | ' + up('\u0390') + ' | ' + up('\u03B0'));
print(up('\uFB00') + ' | ' + up('\uFB03') + ' | ' + up('\uFB06') + ' | ' + up('\u0587') + ' | ' + up('\uFB13'));
print(up('\u1E96') + ' | ' + up('\u1F50') + ' | ' + up('\u1FB6') + ' | ' + up('\u1FB3') + ' | ' + up('\u1F80'));
print('stra\u00DFe'.toUpperCase().length + ' ' + '\uFB03\uFB03'.toUpperCase());
print(low('\u1E9E') + ' | ' + low('\u0130') + ' | ' + low('\u0130X') + ' | ' + low('I\u0307'));

// Letters whose mappings leave their block.
print(up('\u0131') + ' ' + up('\u017F') + ' ' + low('\u212A') + ' ' + low('\u212B') + ' ' + low('\u2126') + ' ' + up('\u0345'));
print(up('\u01C5') + ' ' + low('\u01C5') + ' ' + up('\u01C6') + ' ' + low('\u01C4') + ' ' + up('\u01F2') + ' ' + low('\u01F1'));
print(low('\u13A0') + ' ' + up('\uAB70') + ' ' + up('\u13F8') + ' ' + low('\u2C00') + ' ' + up('\u2D00') + ' ' + low('\u10A0'));
print(up('\u1E9B') + ' ' + up('\u1FBE') + ' ' + low('\u1FBC') + ' ' + up('\u1FBC') + ' ' + low('\u03F4') + ' ' + up('\u03C2'));

// Final_Sigma: a capital sigma lowercases to final sigma when a cased
// letter comes before it and none after, skipping Case_Ignorable ones.
var S = '\u03A3';
var finals = [
  S, '\u0391' + S, '\u0391' + S + '\u0391', '\u0391' + S + '.', '\u0391' + S + ' \u0391',
  '\u0391' + S + '1', '\u0391' + S + "'\u0391", "'" + S, '\u0391.' + S, '\u0391 ' + S,
  '\u0391\u0301' + S, '\u0391' + S + '\u0301', '\u0391' + S + '\u00AD\u0392', '\u0391' + S + '\u00AD',
  '1' + S, S + S, '\u0391' + S + S, 'A' + S, 'a' + S + 'b', '\u0391' + S + '\u0301\u0392',
  '\u0391:' + S + ':', '\u0391\u02B0' + S, '\u0391' + S + '\uD835\uDC00', '\uD835\uDC00' + S
];
var fout = '';
for (var i = 0; i < finals.length; i++) {
  var l = finals[i].toLowerCase();
  var marks = '';
  for (var j = 0; j < l.length; j++) {
    var c = l.charCodeAt(j);
    if (c === 0x3C2) marks = marks + 'F';
    else if (c === 0x3C3) marks = marks + 's';
  }
  fout = fout + (i ? ',' : '') + marks;
}
print(fout);
print('\u039F\u0394\u038C\u03A3 \u0391\u03A3. \u03A3\u039F\u03A6\u039F\u03A3'.toLowerCase());
print(('\u03C3\u03C2'.toUpperCase() === S + S) + ' ' + low(S + S + S));

// Astral letters: Deseret, Osage, Old Hungarian, Adlam, mathematical
// letters (no case mapping).
print(low('\uD801\uDC00') + ' | ' + up('\uD801\uDC28') + ' | ' + low('\uD801\uDCB0') + ' | ' + up('\uD801\uDCD8'));
print(low('\uD803\uDC80') + ' | ' + up('\uD803\uDCC0') + ' | ' + low('\uD83A\uDD00') + ' | ' + up('\uD83A\uDD22') + ' | ' + up('\uD835\uDC1A'));
print(low('X\uD801\uDC00Y\uD801\uDC01') + ' | ' + up('\uD801\uDC28\uD801\uDC29z'));

// Lone and swapped surrogates pass through; the halves of a pair split
// by other text don't combine.
var hi = String.fromCharCode(0xD801), lo1 = String.fromCharCode(0xDC00), lo2 = String.fromCharCode(0xDC28);
print(low(hi + 'A') + ' | ' + low('A' + lo1) + ' | ' + up(lo2 + hi) + ' | ' + up(hi + 'x' + lo2));
print(cps(hi.toLowerCase() + lo1.toLowerCase()) + ' | ' + low(hi + lo1));

// The locale variants without arguments match the plain ones here.
print('\u00DF\u0130\u03A3'.toLocaleUpperCase() + ' ' + cps('\u00DF\u0130\u0391\u03A3'.toLocaleLowerCase()));
print(String.prototype.toUpperCase.length + ' ' + String.prototype.toLowerCase.length + ' ' + String.prototype.toUpperCase.name + ' ' + String.prototype.toLocaleLowerCase.name);

// `this` is coerced with ToString after RequireObjectCoercible.
var tu = String.prototype.toUpperCase, tl = String.prototype.toLowerCase;
print(tu.call(true) + ' ' + tu.call(12.5e-7) + ' ' + tl.call(-Infinity) + ' ' + tu.call({ toString: function () { return 'obj\u00DF'; } }));
print(tl.call({ valueOf: function () { return 'V'; }, toString: function () { return 'T'; } }) + ' ' + tu.call(new String('w\u0131')));
var names = ['null', 'undefined', 'symbol', 'throwing toString'];
var thisVals = [null, undefined, Symbol('s'), { toString: function () { throw new RangeError('x'); } }];
for (var k = 0; k < thisVals.length; k++) {
  try { tu.call(thisVals[k]); print(names[k] + ': no error'); } catch (e) { print(names[k] + ': ' + e.name); }
}

// Round trips and idempotence over Latin, Greek, Cyrillic and Armenian.
// The IPA block (U+0250-02AF) is left out: Unicode 17 gave two of its
// letters uppercase forms, and Node's ICU may not have them yet.
var sumU = 0, sumL = 0, grow = 0, notIdem = 0, roundTrip = 0;
for (var cp = 0; cp < 0x0590; cp++) {
  if (cp === 0x0250) cp = 0x02B0;
  var ch = String.fromCharCode(cp);
  var u = ch.toUpperCase(), lo = ch.toLowerCase();
  for (var a = 0; a < u.length; a++) sumU = (sumU * 31 + u.charCodeAt(a)) % 1000000007;
  for (var b = 0; b < lo.length; b++) sumL = (sumL * 31 + lo.charCodeAt(b)) % 1000000007;
  if (u.length > 1) grow++;
  if (u.toUpperCase() !== u || lo.toLowerCase() !== lo) notIdem++;
  if (u.length === 1 && u !== ch && u.toLowerCase() === ch) roundTrip++;
}
print(sumU + ' ' + sumL + ' ' + grow + ' ' + notIdem + ' ' + roundTrip);
