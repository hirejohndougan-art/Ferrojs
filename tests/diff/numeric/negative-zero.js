// -0 through arithmetic, Math and conversions; printed with Object.is
// because String(-0) is "0".
function show(x) {
  return Object.is(x, -0) ? "-0" : String(x);
}
function row(label, values) {
  print(label + ": " + values.map(show).join(" "));
}

row("unary", [-0, -(0), -(-0), +(-0), -"0", -[], -null, -false]);
row("add", [-0 + -0, -0 + 0, 0 + -0, -0 - 0, 0 - 0, -0 - -0, 5 - 5, -5 + 5]);
row("mul", [0 * -1, -0 * -1, -1 * 0, -0 * 5, 0 * -Infinity, 1e-200 * -1e-200]);
row("div", [0 / -3, -0 / 3, -0 / -3, 1 / -Infinity, -1 / Infinity, 1 / (1 / -0)]);
row("inverse", [1 / -0, 1 / 0, -1 / -0]);
row("Math", [
  Math.round(-0.4), Math.round(-0.5), Math.round(-0.6), Math.round(0.4),
  Math.ceil(-0.5), Math.floor(-0), Math.trunc(-0.9), Math.sign(-0),
  Math.abs(-0), Math.sqrt(-0), Math.min(0, -0), Math.max(-0, 0),
  Math.atan2(-0, 1), Math.sin(-0), Math.fround(-0), Math.cbrt(-0),
]);
row("conv", [Number("-0"), parseFloat("-0"), parseInt("-0"), +"-0.0", Number("-0e5")]);
row("string", [String(-0), (-0).toString(), (-0).toFixed(1), `${-0}`, [-0].join(), JSON.stringify(-0)]);
row("compare", [-0 === 0, -0 == 0, -0 < 0, Object.is(-0, 0), [-0].includes(0), [0].indexOf(-0)]);

// -0 as a property key is "0".
var o = {};
o[-0] = "a";
row("key", [Object.keys(o).join(), o[0], o["-0"]]);

// Increment and decrement land on -0 only through arithmetic, never ++.
var z = -1;
z++;
var w = 1;
w--;
var v = -0;
v++;
v--;
row("incdec", [z, w, v]);

// Integer-looking loops that produce -0.
var out = [];
for (var i = -2; i <= 2; i++) out.push(0 * i, -i * 0);
row("loop", out);
