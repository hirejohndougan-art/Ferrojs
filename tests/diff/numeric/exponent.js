// The exponentiation operator (Number::exponentiate, ECMA-262 6.1.6.1.3)
// differs from C/IEEE pow on several inputs: these are the spec's cases.
function show(x) {
  return Object.is(x, -0) ? "-0" : String(x);
}
function row(label, values) {
  print(label + ": " + values.map(show).join(" "));
}

// Step 1-2: exponent NaN gives NaN; exponent +-0 gives 1, even for NaN base.
row("nan exp", [1 ** NaN, 0 ** NaN, NaN ** NaN]);
row("zero exp", [NaN ** 0, NaN ** -0, Infinity ** 0, (-Infinity) ** -0, 0 ** 0]);
// Step 3: base NaN (exponent not zero) gives NaN.
row("nan base", [NaN ** 1, NaN ** -1, NaN ** Infinity]);
// Steps 4-5: infinite bases.
row("inf base", [Infinity ** 2, Infinity ** -2, Infinity ** 0.5]);
row("-inf base", [
  (-Infinity) ** 3, (-Infinity) ** 2, (-Infinity) ** 2.5,
  (-Infinity) ** -3, (-Infinity) ** -2, (-Infinity) ** -2.5,
]);
// Steps 6-7: zero bases.
row("+0 base", [0 ** 3, 0 ** -3, 0 ** 0.5, 0 ** -0.5]);
row("-0 base", [
  (-0) ** 3, (-0) ** 2, (-0) ** 2.5,
  (-0) ** -3, (-0) ** -2, (-0) ** -2.5,
]);
// Steps 9-11: infinite exponents; |base| = 1 gives NaN (pow gives 1).
row("inf exp", [2 ** Infinity, 0.5 ** Infinity, 2 ** -Infinity, 0.5 ** -Infinity]);
row("one base", [1 ** Infinity, 1 ** -Infinity, (-1) ** Infinity, (-1) ** -Infinity]);
// Step 12: negative finite base, non-integral exponent.
row("neg base", [(-8) ** (1 / 3), (-2) ** 0.5, (-2) ** 3, (-2) ** -2]);
// Ordinary values.
row("plain", [2 ** 10, 2 ** -1, 10 ** 21, 2 ** 53 + 1, 3 ** 0.5 * 3 ** 0.5 === 3]);

// Right associativity and precedence against unary minus in parentheses.
row("assoc", [2 ** 3 ** 2, (2 ** 3) ** 2, (-2) ** 2, 2 ** -2]);
// Operands are coerced with ToNumeric, left first.
var log = [];
var a = { valueOf() { log.push("a"); return 2; } };
var b = { valueOf() { log.push("b"); return 5; } };
row("coerce", [a ** b, "3" ** "2", null ** 0, true ** 7, [] ** 2, [4] ** "0.5"]);
print("order: " + log.join(","));
row("undefined", [undefined ** 0, undefined ** 1, ({}) ** 0]);

// Compound assignment.
var x = 3;
x **= 2;
x **= 0.5;
row("assign", [x]);
var o = { p: 2 };
o.p **= 3;
o["p"] **= -1;
row("member", [o.p]);
var e = [5];
e[0] **= 2;
row("element", [e[0]]);

// Math.pow follows the same algorithm.
row("Math.pow", [
  Math.pow(1, Infinity), Math.pow(-1, -Infinity), Math.pow(NaN, 0),
  Math.pow(-0, -3), Math.pow(-Infinity, 3), Math.pow(-8, 1 / 3),
]);
