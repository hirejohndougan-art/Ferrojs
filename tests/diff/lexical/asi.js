// Automatic semicolon insertion (ECMA-262 §12.10) and the restricted
// productions: return, postfix ++/--, break/continue labels, yield, and
// the places where no semicolon is inserted because the next line
// continues the expression.

// return followed by a line terminator returns undefined.
function r1() {
  return
  42
}
print("return-newline " + r1())

function r2() {
  return (
    42
  )
}
print("return-paren " + r2())

// Postfix ++ may not be preceded by a line terminator: `a\n++b` is `a; ++b`.
var a = 1
var b = 1
a
++b
print("prefix-after-newline " + a + " " + b)

var a2 = 1
var b2 = 1
a2
--
b2
print("prefix-dec-split " + a2 + " " + b2)

var c = 5
c++
print("postfix " + c)

// No semicolon is inserted when the next line can continue the expression.
var d = 1
+ 2
print("plus-continues " + d)

var e = [1, 2, 3]
var f = e
[1]
print("bracket-continues " + f)

var g = "abc"
.length
print("dot-continues " + g)

var h = 10
/ 2 / 5
print("division-continues " + h)

function id(x) { return x }
var i = id
(7)
print("call-continues " + i)

var cond = false
? "yes"
: "no"
print("conditional-continues " + cond)

var compare = 3
< 4
print("relational-continues " + compare)

// break and continue followed by a line terminator ignore what comes next;
// a variable named like the label shows the label was not used.
var outer = "var-not-label"
var log = []
outer: for (var k = 0; k < 3; k++) {
  for (var m = 0; m < 3; m++) {
    if (m === 1) continue
    outer
    log.push(k + "" + m)
    if (m === 2) break
    outer
  }
}
print("labels " + log.join(","))

var log2 = []
outer2: for (var k2 = 0; k2 < 3; k2++) {
  for (var m2 = 0; m2 < 3; m2++) {
    if (m2 === 1) continue outer2
    log2.push(k2 + "" + m2)
  }
}
print("labels-same-line " + log2.join(","))

// A semicolon is inserted before a closing brace and at the end of input.
function brace() { var q = 3; return q }
print("before-brace " + brace())
var oneLine = function () { return 1 + 1 }
print("one-line-fn " + oneLine())

// do-while gets a semicolon after the closing parenthesis.
var n = 0
do n++; while (n < 3) print("do-while " + n)

var s1 = 1; var s2 = 2; print("same-line " + (s1 + s2))

var arrow = (x) =>
  x * 2
print("arrow-body-newline " + arrow(4))

var arrowObj = () =>
  ({ v: 9 })
print("arrow-object-newline " + arrowObj().v)

// yield followed by a line terminator yields undefined.
function* gen() {
  yield
  1
  yield 2
}
var it = gen()
var y1 = it.next().value
var y2 = it.next().value
var y3 = it.next().done
print("yield-newline " + y1 + " " + y2 + " " + y3)

function* gen2() {
  var got = yield
  [1, 2]
  yield got
}
var it2 = gen2()
it2.next()
print("yield-newline-receives " + it2.next("sent").value)

// The defensive leading semicolon.
var arr = [3, 4]
;[0, 1].forEach(function (v) { arr.push(v) })
print("leading-semicolon " + arr.join(","))

var paren = 1
;(function () { paren = 2 })()
print("leading-semicolon-paren " + paren)

var total = 0
for (var t = 0; t < 4; t++)
  total += t
print("for-body " + total)

var w = 0
while (w < 5)
  w += 2
print("while-body " + w)

// A block comment containing a line terminator counts as one for ASI.
function r3() {
  return /*
  */ 99
}
print("multiline-comment-return " + r3())

function r4() {
  return /* same line */ 99
}
print("single-line-comment-return " + r4())

function r5() {
  return // line comment
  99
}
print("line-comment-return " + r5())

// throw is restricted too, but `throw <newline> x` is a syntax error, so
// only the same-line form runs.
try {
  throw "same-line"
} catch (err) {
  print("throw " + err)
}

// let on its own line followed by an identifier is a declaration.
let
lv = 5
print("let-newline " + lv)

// An `if` with an else on the next line, no semicolons.
var branch
if (lv > 3) branch = "big"
else branch = "small"
print("if-else-newline " + branch)

// Getter and setter keywords followed by a newline are still accessors.
var acc = {
  get
  x() { return "getter" },
  set
  x(v) {}
}
print("accessor-newline " + acc.x)

// A newline between `async` and `function` makes `async` an identifier.
var async = "ident"
var afn = function () {
  async
  function inner() { return "plain" }
  return async + " " + inner()
}
print("async-newline " + afn())
