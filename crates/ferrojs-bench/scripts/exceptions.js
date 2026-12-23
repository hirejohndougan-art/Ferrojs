// Throwing and catching: error objects, try/catch/finally, unwinding.
//
// expect: 33334:33333:1666650000:100000
// small: 1000 => 334:333:166500:1000
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 100000;
function thrower(i) {
  if (i % 3 === 0) throw new TypeError('t' + i);
  if (i % 3 === 1) throw new RangeError('r' + i);
  return i;
}
function run(n) {
  var t = 0, r = 0, ok = 0, fin = 0;
  for (var i = 0; i < n; i++) {
    try {
      ok += thrower(i);
    } catch (e) {
      if (e instanceof TypeError) t++;
      else if (e.name === 'RangeError') r++;
    } finally {
      fin++;
    }
  }
  return t + ':' + r + ':' + ok + ':' + fin;
}
print(run(SIZE));
