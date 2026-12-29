// Syntax FerroJS can't compile yet, used on an arguments object:
// for-in, for-of and object spread.

function forIn() {
  var out = [];
  for (var k in arguments) out.push(k);
  return out.join();
}
print(forIn(1, 2, 3));

function forOf() {
  var out = [];
  for (var v of arguments) out.push(v);
  return out.join('-');
}
print(forOf(1, 2, 3));

function objSpread() { return JSON.stringify({ ...arguments }); }
print(objSpread('x', 'y'));
