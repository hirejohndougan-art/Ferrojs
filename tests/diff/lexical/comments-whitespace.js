// Comments, whitespace and line terminators (ECMA-262 §12.2-12.4), and
// the Annex B HTML-like comments allowed in scripts. This file contains
// literal TAB, VT, FF, NBSP, BOM, OGHAM SPACE MARK, EN QUAD,
// HAIR SPACE, NNBSP, MMSP, IDEOGRAPHIC SPACE, LS and PS characters.

// Every WhiteSpace code point separates tokens.
var ws = [
  1	+	2,
  1+2,
  1+2,
  1 + 2,
  1﻿+﻿2,
  1 + 2,
  1 + 2,
  1 + 2,
  1 + 2,
  1 + 2,
  1　+　2,
]
print("whitespace " + ws.join(","))

// Whitespace inside identifiers' surroundings and before calls.
var nb　= "nbsp-separated"
print﻿( "bom-before-paren " + nb)

// Each LineTerminator ends a single-line comment and separates statements.
var lt1 = 1 // comment ends at LF
lt1 += 1
var lt2 = 1 // comment ends at LS lt2 += 1
var lt3 = 1 // comment ends at PS lt3 += 1
print("line-terminators " + [lt1, lt2, lt3].join(","))

// LS and PS trigger ASI after return.
function retLs() { return 5 }
function retPs() { return 5 }
print("return-terminators " + retLs() + "," + retPs())

// LS between statements without semicolons.
var asi1 = 1 var asi2 = 2 var asi3 = asi1 + asi2
print("ls-ps-asi " + asi3)

// A block comment containing LS counts as a line terminator for ASI.
function retCommentLs() { return /* */ 6 }
print("comment-ls-return " + retCommentLs())

// Postfix ++ is not applied across LS.
var pa = 1, pb = 1
pa ++pb
print("ls-restricted-postfix " + pa + " " + pb)

// Comments in odd places.
var /* a */ v /* b */ = /* c */ 3 /* d */ + /* e */ 4 // f
print("inline-comments " + v)
print("comment-in-call " + Math.max(/* x */ 1, /* y */ 2 /* z */))
var obj = { /* k */ a /* l */ : /* m */ 1 /* n */ }
print("comment-in-object " + obj.a)
print("division-not-comment " + (8 / 2 / 2))
var re = 4 /2/ 1
print("spaced-division " + re)
var cmt = 1/*no space*/+/**/2
print("tight-comments " + cmt)
var neg = 5 - /* */ - 2
print("comment-between-minus " + neg)
function /* name */ commented /* params */ (/* none */) /* body */ { return "fn-comments" }
print(commented())

/* // not a line comment */ print("block-with-slashes ok")
/***/ print("stars-only ok")
/** doc **/ print("doc-comment ok")
/* multi
   line
   comment */ print("multiline-block ok")
// /* not a block comment
print("line-with-block-opener ok")

// HTML-like comments (Annex B.1.1), valid in scripts.
var html = 1 <!-- everything after this on the line is a comment
print("html-open-comment " + html)
var html2 = 2
--> a closing HTML comment at the start of a line
print("html-close-comment " + html2)
var html3 = 3 /* block
*/ --> a closing HTML comment after a multi-line block comment
print("html-close-after-block " + html3)
  --> leading whitespace before --> is allowed
print("html-close-indented ok")
/* first */ /* second
*/ /* third */ --> after several comments
print("html-close-after-comments ok")

// Mid-line `-->` is the postfix decrement followed by `>`.
var x = 5
var cmp = x --> 0
print("decrement-greater " + cmp + " " + x)

// `<!--` is a comment even without a space after it.
var y = 3<!--y
print("html-open-tight " + y)

// Comments inside template substitutions but not inside the template text.
var tpl = `a${/* c */ 1 // d
}b/* not a comment */`
print("template-comments " + tpl)

// Comment-like text inside strings and regular-expression-like division.
var str = "// not a comment" + '/* nor this */' + "<!-- nor this -->"
print("strings-with-comment-text " + str.length)
