// Sloppy functions with mapped parameters can assign to `arguments`;
// the parameters stay what they were.

// Sloppy mode: `arguments` can be reassigned like a variable.
function reassign(a) {
  arguments = [9, 8];
  a = 'param';
  return arguments[0] + ' ' + a;
}
print(reassign(1));
