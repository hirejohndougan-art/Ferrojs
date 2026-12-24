// A runtime ReferenceError from the temporal dead zone at the top level:
// the lines before it print, the rest of the script never runs.
print('before');
function readEarly() {
  return lateBinding;
}
print(typeof readEarly);
readEarly();
let lateBinding = 'never initialized in time';
print('never printed');
