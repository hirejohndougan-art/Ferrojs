// A thrown primitive has no constructor name; both engines report the
// value itself.
print('before');
function fail() {
  throw 'plain string';
}
fail();
print('never printed');
