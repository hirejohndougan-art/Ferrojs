// Identifier names (ECMA-262 §12.7): Unicode letters, escapes, reserved
// words as property names, and contextual keywords used as identifiers.

var café = "unicode-letter"
var \u0061bc = "escaped"
var \u{62}cd = "braced-escape"
var $ = "dollar", _ = "underscore", $_$ = "mixed"
var ℮ = "other-id-start"
var x\u200C = "zwnj"
var y\u200D = "zwj"
var ゆ = "hiragana"
var Ωmega = "greek"
var a0\u0030 = "escaped-digit"
var 𐐀 = "astral-letter"
print([café, abc, bcd, $, _, $_$, ℮, x\u200C, y\u200D, ゆ, Ωmega, a00, 𐐀].join(","))

// An escaped identifier names the same binding as the unescaped one.
var same = 1
\u0073ame = 2
s\u{61}me += 1
print("escaped-same-binding " + same)

// Escapes in property names and member access.
var esc = { \u0070rop: "p", "\u0071": "q" }
print("escaped-props " + esc.prop + esc.\u0070rop + esc.q + Object.keys(esc).join(""))

// Reserved words are fine as property names, in literals and after a dot.
var o = {
  if: 1, class: 2, function: 3, new: 4, typeof: 5, delete: 6, in: 7,
  instanceof: 8, return: 9, var: 10, null: 11, true: 12, false: 13,
  this: 14, super: 15, import: 16, export: 17, enum: 18, default: 19,
  break: 20, case: 21, catch: 22, const: 23, continue: 24, debugger: 25,
  do: 26, else: 27, extends: 28, finally: 29, for: 30, switch: 31,
  throw: 32, try: 33, void: 34, while: 35, with: 36, yield: 37, let: 38,
  static: 39, await: 40, async: 41, of: 42, get: 43, set: 44, undefined: 45,
}
var sum = o.if + o.class + o.function + o.new + o.typeof + o.delete +
  o.in + o.instanceof + o.return + o.var + o.null + o.true + o.false +
  o.this + o.super + o.import + o.export + o.enum + o.default + o.break +
  o.case + o.catch + o.const + o.continue + o.debugger + o.do + o.else +
  o.extends + o.finally + o.for + o.switch + o.throw + o.try + o.void +
  o.while + o.with + o.yield + o.let + o.static + o.await + o.async +
  o.of + o.get + o.set + o.undefined
print("reserved-props " + sum + " " + Object.keys(o).length)

// Shorthand-looking reserved names need the long form; quoted keys equal
// unquoted ones.
var q = { "if": "quoted", 'class': "single" }
print("quoted-reserved " + q.if + " " + q.class)

// Methods and accessors with reserved names.
var m = {
  get if() { return "g" },
  class() { return "m" },
  set new(v) { this._n = v },
  async() { return "async-method" },
  get() { return "get-method" },
  set(v) { return "set-" + v },
  static() { return "static-method" },
}
m.new = 7
print("reserved-methods " + m.if + m.class() + m._n + " " + m.async() + " " + m.get() + " " + m.set(1) + " " + m.static())

class K {
  static delete() { return "static-delete" }
  return() { return "proto-return" }
  get typeof() { return "getter-typeof" }
  static static() { return "static-static" }
  get get() { return "get-get" }
  set set(v) { this.v = v }
  async() { return "async-named" }
  constructor() { this.v = 0 }
}
var kk = new K()
kk.set = 5
print("reserved-class-members " + K.delete() + " " + kk.return() + " " + kk.typeof + " " + K.static() + " " + kk.get + " " + kk.v + " " + kk.async())

// Contextual keywords as identifiers in sloppy code.
var let_ = (function () { var let = 1; return let })()
var yield_ = (function () { var yield = 2; return yield })()
var async = 3, of = 4, get = 5, set = 6
var static_ = (function () { var static = 7; return static })()
var await = 8
var implements_ = (function () { var implements = 9, package = 10; return implements + package })()
print("contextual " + [let_, yield_, async, of, get, set, static_, await, implements_].join(","))

function async2(async) { return async + 1 }
function of2(of) { return of * 2 }
function let3(let) { return let - 1 }
print("contextual-params " + async2(1) + " " + of2(2) + " " + let3(3))

// `async` called as a function and used in expressions.
var asyncFn = function (x) { return "called-" + x }
var asyncObj = { async: asyncFn }
print("async-call " + asyncObj.async(1))

// `let` as an identifier in an expression statement, `let[` aside.
var letObj = (function () { var let = { x: 1 }; let.x = 2; return let.x })()
print("let-member " + letObj)

// Labels may reuse contextual keywords and variable names.
var labelLog = []
async: for (var i = 0; i < 2; i++) {
  yield: for (var j = 0; j < 2; j++) {
    if (j === 1) continue async
    labelLog.push(i + "" + j)
  }
}
print("contextual-labels " + labelLog.join(","))

// Unicode escapes are allowed in labels and in shorthand properties.
var sh = 3
var shObj = { s\u0068 }
print("escaped-shorthand " + shObj.sh)
l\u0061bel: for (var z = 0; z < 3; z++) { if (z === 1) break label }
print("escaped-label " + z)

// Identifiers differing only by normalisation are different bindings.
var \u00e9 = "precomposed"
var e\u0301 = "combining"
print("normalisation " + \u00e9 + " " + e\u0301)
