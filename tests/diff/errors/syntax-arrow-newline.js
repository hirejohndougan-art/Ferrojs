// No line terminator is allowed between arrow parameters and `=>`
// (§15.3).
print('never printed');
var f = (x)
=> x;
