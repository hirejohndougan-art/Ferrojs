// In strict code, `delete` applied to a bare identifier is an early
// SyntaxError (§13.5.1.1), even inside parentheses: nothing runs.
'use strict';
print('never printed');
var x = 1;
function f() {
  return delete (x);
}
