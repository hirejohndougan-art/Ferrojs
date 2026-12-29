// Mapped arguments with repeated parameter names (§10.4.4.7 step 17:
// the last parameter with a name is the one mapped).

// Duplicate parameter names: the last one with that name is mapped.
function dup(x, x) {
  arguments[1] = 'second';
  arguments[0] = 'first';
  return x + ' ' + arguments.length;
}
print(dup(1, 2));
function dupShort(x, x) {
  x = 'set';
  return String(arguments[0]) + ' ' + String(arguments[1]);
}
print(dupShort(1));
