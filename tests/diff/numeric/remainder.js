// The remainder operator (Number::remainder, ECMA-262 6.1.6.1.6): the
// result takes the sign of the dividend; -0 survives.
function show(x) {
  return Object.is(x, -0) ? "-0" : String(x);
}
function row(label, values) {
  print(label + ": " + values.map(show).join(" "));
}

row("signs", [7 % 3, -7 % 3, 7 % -3, -7 % -3]);
row("zero dividend", [0 % 5, -0 % 5, 0 % -5, -0 % -5]);
row("neg to zero", [-6 % 3, -6 % -3, 6 % -3, -4 % 2]);
row("nan", [NaN % 2, 2 % NaN, 5 % 0, 5 % -0, Infinity % 2, -Infinity % 2]);
row("inf divisor", [5 % Infinity, -5 % Infinity, 5 % -Infinity, -0 % Infinity]);
row("fractions", [5.5 % 2, -5.5 % 2, 0.3 % 0.1, 1 % 0.2, 2 ** 53 % 3]);
row("tiny", [Number.MIN_VALUE % 1, 1 % Number.MIN_VALUE, -Number.MIN_VALUE % 1]);
row("big", [1e308 % 7, Number.MAX_VALUE % 2, 1e21 % 10, -1e17 % 3]);
row("coerce", ["17" % "5", "-9" % 4, true % 2, null % 3, [] % 1, "x" % 2]);

var r = -10;
r %= 4;
var m = { v: 9 };
m.v %= -4;
row("assign", [r, m.v]);

// Remainder in integer loops (a fast path in many engines).
var acc = [];
for (var i = -5; i <= 5; i++) acc.push(i % 3);
row("loop", acc);
var negs = [];
for (var j = -4; j <= 0; j++) negs.push(j % 2);
row("loop neg", negs);
