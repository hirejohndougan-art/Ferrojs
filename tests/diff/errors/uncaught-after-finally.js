// finally blocks run on the way out, at every level, before the error
// reaches the top uncaught.
function inner() {
  try {
    throw new RangeError('escapes');
  } finally {
    print('inner finally');
  }
}
function outer() {
  try {
    inner();
  } finally {
    print('outer finally');
  }
  print('never printed');
}
try {
  outer();
} finally {
  print('top finally');
}
print('never printed');
