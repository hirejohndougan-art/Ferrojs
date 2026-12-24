// Compound, logical and nullish assignment: the target is evaluated once,
// the short-circuit forms do not assign when they short-circuit, and the
// result of the expression is the assigned value.
var log = '';
function note(s) {
  log += (log === '' ? '' : ',') + s;
}

var a = 10;
a += 5;
a -= 3;
a *= 2;
a /= 4;
a %= 4;
a **= 3;
print('arith ' + a);

var s = 'ab';
s += 'cd';
s += 1;
s += null;
print('str ' + s);

var n = 1;
var r = (n += 2);
print('result ' + r + ' ' + n);

var chain1;
var chain2;
chain1 = chain2 = 7;
print('chain ' + chain1 + ' ' + chain2);

var obj = { count: 0 };
function target() {
  note('target');
  return obj;
}
function key() {
  note('key');
  return 'count';
}
target()[key()] += 1;
target()[key()] *= 10;
print('once ' + obj.count + ' ' + log);
log = '';

var o = { a: 0, b: 1, c: null, d: undefined, e: '' };
function rhs(v) {
  note('rhs ' + v);
  return v;
}
o.a ||= rhs('A');
o.b ||= rhs('B');
o.a &&= rhs('AA');
o.e &&= rhs('E');
o.c ??= rhs('C');
o.d ??= rhs('D');
o.b ??= rhs('B2');
print('logical ' + o.a + ' ' + o.b + ' ' + o.c + ' ' + o.d + ' ' + o.e);
print('calls ' + log);
log = '';

var setterCalls = 0;
var acc = {
  get v() {
    note('get');
    return 1;
  },
  set v(x) {
    setterCalls++;
    note('set ' + x);
  }
};
acc.v ||= 5;
acc.v &&= 6;
acc.v ??= 7;
acc.v += 1;
print('accessor ' + setterCalls + ' ' + log);
log = '';

var u;
var res = (u ??= 'filled');
print('nullish result ' + res + ' ' + u);
var z = 0;
var res2 = (z ||= 'or');
var res3 = (z &&= 'and');
print('logical result ' + res2 + ' ' + res3 + ' ' + z);

var lu;
lu ||= 1;
lu &&= lu + 1;
var ln = null;
ln ??= 'n';
print('locals ' + lu + ' ' + ln);

var box = { 0: 1, 1: 2, 2: 3 };
var idx = 0;
box[idx++] += 10;
print('index once ' + box[0] + ' ' + box[1] + ' ' + idx);

function counter() {
  var c = 0;
  return function () {
    c += 1;
    return c;
  };
}
var next = counter();
next();
next();
print('closure ' + next());

function outer() {
  var v = 1;
  function inner() {
    v *= 5;
    v -= 1;
  }
  inner();
  inner();
  return v;
}
print('captured ' + outer());

try {
  undeclaredVariableForTest += 1;
  print('no throw');
} catch (e) {
  print('undeclared ' + e.name);
}
try {
  undeclaredVariableForTest2 ??= 1;
  print('no throw');
} catch (e) {
  print('undeclared nullish ' + e.name);
}
