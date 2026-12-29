// ToInt32 and ToUint32 (ECMA-262 7.1.6, 7.1.7) through the bitwise and
// shift operators: wrap-around, NaN and infinities, large doubles.
function show(x) {
  return Object.is(x, -0) ? "-0" : String(x);
}
function row(label, values) {
  print(label + ": " + values.map(show).join(" "));
}

var inputs = [
  0, -0, 1.9, -1.9, 2147483647, 2147483648, -2147483648, -2147483649,
  4294967295, 4294967296, 4294967297, 2 ** 53, 2 ** 53 + 2, -(2 ** 53),
  1e21, -1e21, 1e300, NaN, Infinity, -Infinity, 2 ** 31 + 0.5, -(2 ** 32) - 0.5,
];
row("|0", inputs.map((v) => v | 0));
row(">>>0", inputs.map((v) => v >>> 0));
row("~", inputs.map((v) => ~v));
row("&-1", inputs.map((v) => v & -1));
row("^0", inputs.map((v) => v ^ 0));

// Shift counts use only the low five bits of ToUint32(count).
row("count", [1 << 31, 1 << 32, 1 << 33, 1 << -1, 1 << 37.9, 1 << NaN, 1 << "33"]);
row(">> count", [-16 >> 2, -16 >> 34, -1 >> 31, -1 >> 32, 8 >> -30]);
row(">>> count", [-16 >>> 2, -16 >>> 0, -1 >>> 31, -1 >>> 32, 1 >>> 0]);
row("<< wrap", [0x40000000 << 1, 0x7fffffff << 1, 3 << 30, -1 << 31]);

// Results are signed except for >>>.
row("signed", [0xffffffff | 0, 0x80000000 & 0x80000000, 0x80000000 >>> 0, 0xffffffff ^ 0]);
row("unsigned", [-1 >>> 0, (-1 >>> 0) + 1, -2147483648 >>> 0, 3000000000 >>> 1]);

// Coercion: strings, booleans, objects with valueOf, hex strings.
var order = [];
var p = { valueOf() { order.push("p"); return 12; } };
var q = { valueOf() { order.push("q"); return 2; } };
row("coerce", ["0x10" | 0, " 12 " | 0, "1e3" | 0, true << 4, null | 7, undefined | 7, [5] ^ 1]);
row("objects", [p >>> q, p << q, p & q]);
print("order: " + order.join(","));

// Compound forms.
var c = 5;
c <<= 30;
var d = -1;
d >>>= 28;
var e = 0xff;
e &= 0x0f;
e |= 0x100;
e ^= 0x101;
row("assign", [c, d, e]);

// Common idioms.
row("idioms", [
  ~~3.7, ~~-3.7, (2 ** 32 + 5) | 0, Math.floor(-0.5) | 0,
  (-5 >>> 0).toString(16), (255).toString(2).length, 1 << 30 << 1 << 1,
]);
