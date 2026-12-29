// `throw` may not be followed by a line terminator (ECMA-262 §12.10):
// a parse-phase SyntaxError, so nothing is printed.
print('never printed');
throw
new Error('x');
