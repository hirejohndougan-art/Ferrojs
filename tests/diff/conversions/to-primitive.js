// ToPrimitive (ECMA-262 7.1.1) and OrdinaryToPrimitive: which method is
// called, in which order, with which hint, and what is thrown.
var log = [];
function tracker(name, valueOfResult, toStringResult) {
  return {
    valueOf: function () { log.push(name + '.valueOf'); return valueOfResult; },
    toString: function () { log.push(name + '.toString'); return toStringResult; },
  };
}
function flush(label, result) {
  print(label + ' -> ' + String(result) + ' [' + log.join(',') + ']');
  log = [];
}

// Hint "default" (binary +, ==) and "number" (-, <) try valueOf first.
var a = tracker('a', 1, 'A');
flush('a + 1', a + 1);
flush('a - 1', a - 1);
flush('a + ""', a + '');
flush('a == 1', a == 1);
flush('a < 2', a < 2);
flush('+a', +a);
// Hint "string" (template literal, String(), property key) tries toString first.
flush('`${a}`', `${a}`);
flush('String(a)', String(a));
var o = {};
o[a] = 'keyed';
flush('o[a] keys', Object.keys(o).join('|'));

// valueOf returning an object falls through to toString, and the other way.
var b = tracker('b', {}, 'B');
flush('b + 1', b + 1);
flush('b * 2', b * 2);
var c = tracker('c', 7, {});
flush('`${c}`', `${c}`);
flush('String(c)', String(c));

// Both return objects: TypeError after calling both.
var d = tracker('d', {}, {});
try { d + 1; } catch (e) { log.push(e.name); }
flush('d + 1', 'threw');
try { `${d}`; } catch (e) { log.push(e.name); }
flush('`${d}`', 'threw');

// Non-callable valueOf is skipped, not called.
var e1 = { valueOf: 5, toString: function () { log.push('e1.toString'); return '9'; } };
flush('e1 * 1', e1 * 1);
var e2 = { valueOf: null, toString: undefined };
try { e2 + 1; } catch (err) { log.push(err.name); }
flush('e2 + 1', 'threw');

// Symbol.toPrimitive takes priority and receives the hint.
var hints = [];
var tp = {};
tp[Symbol.toPrimitive] = function (hint) { hints.push(hint); return hint === 'number' ? 42 : 'str:' + hint; };
tp.valueOf = function () { hints.push('valueOf!'); return 0; };
print(String(tp + 1) + ' ' + String(tp * 1) + ' ' + `${tp}` + ' ' + String(tp) + ' ' + (tp == 'str:default'));
print(hints.join(','));
hints = [];
print(String(tp < 50) + ' ' + String(+tp) + ' ' + hints.join(','));

// Symbol.toPrimitive returning an object throws TypeError.
var bad = {};
bad[Symbol.toPrimitive] = function () { return {}; };
try { bad + ''; print('no throw'); } catch (err) { print('object result: ' + err.name); }
// Non-callable Symbol.toPrimitive (other than undefined/null) throws.
var bad2 = {};
bad2[Symbol.toPrimitive] = 1;
try { bad2 + ''; print('no throw'); } catch (err) { print('non-callable: ' + err.name); }
var ok = {};
ok[Symbol.toPrimitive] = undefined;
ok.toString = function () { return 'fallback'; };
print('undefined toPrimitive: ' + `${ok}`);
var ok2 = {};
ok2[Symbol.toPrimitive] = null;
ok2.valueOf = function () { return 3; };
print('null toPrimitive: ' + (ok2 * 2));

// Errors thrown from the methods propagate unchanged.
var thrower = { valueOf: function () { throw new RangeError('x'); } };
try { thrower + 1; } catch (err) { print('propagated: ' + err.name); }

// Inherited methods are found through the prototype chain.
function P() {}
P.prototype.valueOf = function () { return 100; };
P.prototype.toString = function () { return 'P!'; };
var p = new P();
print(String(p + 1) + ' ' + `${p}` + ' ' + String(p > 99));

// Arrays and functions use Object.prototype.valueOf (returns the object),
// so they fall through to toString.
print([1, [2, 3]] + 1);
print([] * 1);
print([5] * 2);
print([1, 2] * 2);
print(String({} + 1));
