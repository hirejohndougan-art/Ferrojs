// String.prototype methods are generic: they coerce `this` with
// RequireObjectCoercible and ToString before they look at their arguments.
// Covers non-string receivers, null/undefined receivers and the order in
// which `this` and the arguments are converted.
var log = [];
function tracked(name, value) {
  return {
    toString: function () { log.push(name); return value; },
    valueOf: function () { log.push(name + '.valueOf'); return 0; }
  };
}
function take() { var s = log.join(','); log = []; return s; }

var P = String.prototype;
print(P.charAt.call(12345, 2) + ' ' + P.slice.call(true, 1) + ' ' + P.indexOf.call(1e21, '2') + ' ' + P.toUpperCase.call({ toString: function () { return 'obj'; } }));
print(P.at.call([1, 2, 3], -1) + ' ' + P.includes.call([1, 2, 3], '2,3') + ' ' + P.split.call(123.5, '.').join('|') + ' ' + P.repeat.call(7, 3));
print(P.trim.call({ toString: function () { return '  t  '; } }) + '|' + P.padStart.call(5, 3, 0) + '|' + P.concat.call(1, 2, 3));

var names = ['at', 'charAt', 'charCodeAt', 'codePointAt', 'concat', 'endsWith', 'includes', 'indexOf',
  'lastIndexOf', 'padEnd', 'padStart', 'repeat', 'slice', 'split', 'startsWith', 'substr', 'substring',
  'toLowerCase', 'toUpperCase', 'trim', 'trimStart', 'trimEnd', 'isWellFormed', 'toWellFormed'];
var thrown = [];
for (var i = 0; i < names.length; i++) {
  var kinds = '';
  try { P[names[i]].call(undefined, 'a'); kinds += 'none'; } catch (e) { kinds += e.name; }
  try { P[names[i]].call(null, 'a'); kinds += '/none'; } catch (e) { kinds += '/' + e.name; }
  thrown.push(names[i] + ':' + kinds);
}
print(thrown.join(' '));

// `this` is converted before any argument.
P.indexOf.call(tracked('this', 'abcabc'), tracked('search', 'c'), tracked('pos', 3));
print('indexOf: ' + take());
P.slice.call(tracked('this', 'abcdef'), tracked('start', 1), tracked('end', 2));
print('slice: ' + take());
P.padStart.call(tracked('this', 'x'), tracked('len', 4), tracked('fill', '-'));
print('padStart: ' + take());
P.startsWith.call(tracked('this', 'abc'), tracked('search', 'b'), tracked('pos', 1));
print('startsWith: ' + take());
P.concat.call(tracked('this', 'a'), tracked('one', 'b'), tracked('two', 'c'));
print('concat: ' + take());
P.substring.call(tracked('this', 'abcdef'), tracked('start', 4), tracked('end', 1));
print('substring: ' + take());
P.split.call(tracked('this', 'a-b'), tracked('sep', '-'), tracked('limit', 5));
print('split: ' + take());

// A throwing `this` conversion stops before the arguments are touched.
try {
  P.indexOf.call({ toString: function () { throw new RangeError('this'); } }, tracked('search', 'x'));
} catch (e) { print('this throws: ' + e.name + ' [' + take() + ']'); }
// A throwing argument conversion stops the later ones.
try {
  P.slice.call('abc', { valueOf: function () { throw new SyntaxError('arg'); } }, tracked('end', 2));
} catch (e) { print('arg throws: ' + e.name + ' [' + take() + ']'); }
// Symbols cannot become strings, as receiver or as argument.
try { P.charAt.call(Symbol('s'), 0); } catch (e) { print('symbol this: ' + e.name); }
try { 'abc'.indexOf(Symbol('s')); } catch (e) { print('symbol arg: ' + e.name); }
try { 'abc'.padEnd(5, Symbol('s')); } catch (e) { print('symbol fill: ' + e.name); }
print('abc'.slice(Object(1)) + ' ' + 'abc'.charAt({ valueOf: function () { return 2; } }) + ' ' + 'abc'.at(new Number(-2)));

// toString and valueOf only accept strings and String objects.
print(P.toString.call('p') + P.valueOf.call(new String('q')) + ' ' + P.toString.length + P.valueOf.length);
var tv = [1, {}, null, undefined, Symbol.iterator];
var out = [];
for (var j = 0; j < tv.length; j++) {
  try { P.toString.call(tv[j]); out.push('ok'); } catch (e) { out.push(e.name); }
  try { P.valueOf.call(tv[j]); out.push('ok'); } catch (e) { out.push(e.name); }
}
print(out.join(','));
var fake = Object.create(P);
try { fake.toString(); } catch (e) { print('inherited toString: ' + e.name); }
