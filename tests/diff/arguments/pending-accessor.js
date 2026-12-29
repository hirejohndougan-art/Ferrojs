// Accessor elements on an arguments object (§10.4.4.2 step 6:
// defining one ends the mapping).

// Replacing the element with an accessor ends the mapping.
function defineAccessor(a) {
  Object.defineProperty(arguments, '0', {
    get: function () { return 'getter'; },
    configurable: true,
  });
  a = 'param';
  return a + ' ' + arguments[0];
}
print(defineAccessor(1));
