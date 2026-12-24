// Unbounded recursion that nothing catches ends the script with a
// RangeError.
print('before');
function forever(n) {
  return forever(n + 1) + 1;
}
forever(0);
print('never printed');
