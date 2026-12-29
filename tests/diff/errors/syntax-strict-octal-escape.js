// Legacy octal escapes are a SyntaxError in strict code (§12.9.4.1).
'use strict';
print('never printed');
var s = '\07';
