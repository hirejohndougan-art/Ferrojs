// Legacy octal literals are a SyntaxError in strict code (§12.9.3.1).
'use strict';
print('never printed');
var n = 010;
