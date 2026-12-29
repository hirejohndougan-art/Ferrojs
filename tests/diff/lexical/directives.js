// Directive prologues (ECMA-262 §11.2.1): only an exact, unescaped
// 'use strict' string-literal statement at the start of a body turns on
// strict mode. Strictness is observed through `this` in a plain call.

function isStrict() { return this === undefined }

function plain() { return this === undefined }
print("plain " + plain())

function strict1() { "use strict"; return this === undefined }
print("double-quoted " + strict1())

function strict2() { 'use strict'; return this === undefined }
print("single-quoted " + strict2())

function afterOther() { "other directive"; "use strict"; return this === undefined }
print("after-other-directive " + afterOther())

function noSemicolon() {
  "use strict"
  return this === undefined
}
print("asi-directive " + noSemicolon())

function escaped() { "use\x20strict"; return this === undefined }
print("escaped-space " + escaped())

function escaped2() { "use \u0073trict"; return this === undefined }
print("escaped-letter " + escaped2())

function continued() { "use \
strict"; return this === undefined }
print("line-continuation " + continued())

function parens() { ("use strict"); return this === undefined }
print("parenthesised " + parens())

function notFirst() { var x = 1; "use strict"; return this === undefined }
print("not-first " + notFirst())

function upper() { "USE STRICT"; return this === undefined }
print("upper-case " + upper())

function extraSpace() { "use  strict"; return this === undefined }
print("extra-space " + extraSpace())

function template() { `use strict`; return this === undefined }
print("template " + template())

function concatenated() { "use " + "strict"; return this === undefined }
print("concatenated " + concatenated())

function member() { "use strict".length; return this === undefined }
print("member-expression " + member())

function comma() { "use strict", 0; return this === undefined }
print("comma-expression " + comma())

function afterComment() { /* c */ "use strict"; return this === undefined }
print("after-comment " + afterComment())

function inBlock() { { "use strict" } return this === undefined }
print("in-block " + inBlock())

// A directive followed by an expression on the next line that continues
// it is no longer a directive.
function continuedExpr() {
  "use strict"
  + 1
  return this === undefined
}
print("continued-expression " + continuedExpr())

function continuedMember() {
  "use strict"
  .length
  return this === undefined
}
print("continued-member " + continuedMember())

// Strictness is inherited by nested functions and arrows.
function outer() {
  "use strict"
  function inner() { return this === undefined }
  var arrow = () => (function () { return this === undefined })()
  return inner() + " " + arrow()
}
print("nested " + outer())

// Class bodies are always strict.
class C {
  m() { return (function () { return this === undefined })() }
  static s() { return isStrictInner() }
}
function isStrictInner() { return this === undefined }
print("class-body " + new C().m() + " " + C.s())

// Arrow function bodies take directives too.
var arrowStrict = () => { "use strict"; return (function () { return this === undefined })() }
print("arrow-directive " + arrowStrict())

// Method bodies with a directive.
var obj = { m() { "use strict"; return (function () { return this === undefined })() } }
print("method-directive " + obj.m())

// Strict mode changes observable behaviour: assignment to a read-only
// property throws, arguments is unmapped.
function strictAssign() {
  "use strict"
  var o = Object.freeze({ a: 1 })
  try { o.a = 2; return "no-throw" } catch (e) { return e.name }
}
function sloppyAssign() {
  var o = Object.freeze({ a: 1 })
  try { o.a = 2; return "no-throw" } catch (e) { return e.name }
}
print("frozen-assign " + strictAssign() + " " + sloppyAssign())

function strictArgs(a) { "use strict"; a = 2; return arguments[0] }
function sloppyArgs(a) { a = 2; return arguments[0] }
function escapedArgs(a) { "use\x20strict"; a = 2; return arguments[0] }
print("arguments-mapping " + strictArgs(1) + " " + sloppyArgs(1) + " " + escapedArgs(1))
