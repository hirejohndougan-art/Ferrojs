// A code point escape above U+10FFFF is a SyntaxError (§12.9.4.1).
print('never printed');
var s = '\u{110000}';
