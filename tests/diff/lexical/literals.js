// Numeric and string literal forms (ECMA-262 §12.9) and their values.
// Raw U+2028 / U+2029 characters appear in string literals below on
// purpose (allowed since ES2019).

var nums = [
  0, 0.5, .5, 5., 1e3, 1E3, 1e+3, 1e-3, 2.5e2, .5e1, 0e0, 0.0e-0,
  0x1F, 0X1f, 0xabcdef, 0XABCDEF, 0o17, 0O17, 0b101, 0B101,
  1_000, 1_000.000_1, 0xF_F, 0b1_0, 0o7_7, 1e1_0, .0_1,
  0.000001, 0.0000001, 1e21, 1e-7, 123456789012345680000,
  9007199254740993, 1.7976931348623157e308, 5e-324, 2e-324, 3e-324,
  1.7976931348623158e308, 1.7976931348623159e308, 2e308,
  0x1fffffffffffff, 0x20000000000001, 0b11111111111111111111111111111111,
]
print("numbers " + nums.join(" "))

// Legacy octal and non-octal decimal literals (sloppy mode only).
print("legacy-octal " + [010, 08, 09.5, 0777, 00, 019].join(" "))

// Negative zero from literals.
print("neg-zero " + (1 / -0) + " " + (1 / 0e5) + " " + (1 / -0.0) + " " + Object.is(-0x0, -0))

// Numeric literals as property keys are canonicalised by ToString.
var o = { 0x10: "hex", 1e2: "exp", .5: "half", 1_0: "sep", 0b11: "bin", 1e21: "big", 0o7: "oct", 1.50: "trail" }
print("numeric-keys " + Object.keys(o).join(","))
print("numeric-key-lookup " + o[16] + " " + o["100"] + " " + o[0.5] + " " + o["1e+21"] + " " + o[1.5])

class NK { 0x2() { return "hex-method" } static 1e1() { return "exp-static" } }
print("numeric-class-keys " + new NK()[2]() + " " + NK[10]())

// Member access on a numeric literal.
print("member-on-number " + 1..toString() + " " + 1.5.toFixed(1) + " " + (2).toString(2) + " " + 0x10.toString() + " " + 1 .toString() + " " + 1e1.toString())

// String escapes.
var escapes = [
  "\x41", "\u0042", "\u{43}", "\u{0000000044}", "\u{1F600}".length, "\103", "\0".charCodeAt(0),
  "\b".charCodeAt(0), "\f".charCodeAt(0), "\v".charCodeAt(0),
  "\t".charCodeAt(0), "\r".charCodeAt(0), "\n".charCodeAt(0),
  "\q", "\'", '\"', "\\".length, "\a\c\d\e\g\h\i\j\k\l\m\o\p\s\w\y\z",
  "a\
b",
  "\u2028".charCodeAt(0), "\u2029".charCodeAt(0),
  "\uD83D\uDE00" === "\u{1F600}", "\u{10FFFF}".length, "\u{10FFFF}".charCodeAt(1),
  "\x7f".charCodeAt(0), "\xFF".charCodeAt(0),
  "\1\2\3\4\5\6\7".length, "\12".charCodeAt(0), "\123".charCodeAt(0), "\400".length, "\0a".length,
]
print("escapes " + escapes.join("|"))

// \8 and \9 are allowed in sloppy strings and mean the digit itself.
print("non-octal-escapes " + "\8\9")

// U+2028 and U+2029 written directly in a string literal.
var ls = "a b"
var ps = 'a b'
print("line-separators " + ls.length + " " + ps.length + " " + ls.charCodeAt(1).toString(16) + " " + ps.charCodeAt(1).toString(16))

// Line continuations: backslash before LF, U+2028 and U+2029.
var cont = ["x\
y", "x\ y", "x\ y"]
print("continuations " + cont.join(","))

// Other unusual characters inside strings are kept as is.
var odd = "\uFEFF\u00A0\u200B\u0000"
print("odd-chars " + odd.length + " " + odd.charCodeAt(0) + " " + odd.charCodeAt(3))
print("raw-bom " + "﻿".charCodeAt(0) + " " + " ".charCodeAt(0))

// Template literals: escapes, newlines and substitutions.
var t1 = `a\nb`
var t2 = `a
b`
var t3 = `\``
var t4 = `$`
var t5 = `\${1}`
var t6 = `${"$"}{1}`
var t7 = `${1}${2}${`${3}`}`
var t8 = `a b`
var t9 = `\u{1F600}\x41\0`
var t10 = `line\
continued`
print("templates " + [t1.length, t2.length, t2.charCodeAt(1), t3, t4, t5, t6, t7, t8.length, t9.length, t10].join("|"))

// Nested braces inside a substitution.
var t11 = `${ { a: 1 }.a }-${ (function () { return "f" })() }-${ [1, 2].map(function (x) { return x * 2 }).join("") }`
print("template-braces " + t11)

// String literals with both quote kinds.
print("quotes " + ["'", '"', '\'"', "\"'", `'"`].join(" "))

// Different literal spellings of the same key name one property.
var dup = { "1": "a", 1: "b", 1.0: "c", "01": "d", 0.1e1: "e", "\u0061": "f", a: "g" }
print("duplicate-keys " + Object.keys(dup).join(",") + " " + dup[1] + " " + dup["01"] + " " + dup.a)
var big = { 999999999999999999999: 1, 0.0000001: 2, 1e-7: 3 }
print("canonical-keys " + Object.keys(big).join(",") + " " + big["1e-7"])

// Array index literals at the 2^32 - 2 boundary.
var arr = []
arr["4294967294"] = 1
arr[4294967295] = 2
print("index-boundary " + arr.length + " " + Object.keys(arr).join(","))
