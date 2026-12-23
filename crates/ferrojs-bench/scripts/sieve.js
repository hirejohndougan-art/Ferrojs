// Sieve of Eratosthenes over an object used as an integer-keyed table
// (FerroJS has no array literals yet; the indexed path is the same one
// arrays use for elements).
//
// expect: 95920
// small: 1000 => 1680
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 100000;
function sieve(limit) {
  var composite = {};
  for (var i = 0; i <= limit; i++) composite[i] = false;
  var count = 0;
  for (var p = 2; p <= limit; p++) {
    if (!composite[p]) {
      count++;
      for (var m = p * p; m <= limit; m += p) composite[m] = true;
    }
  }
  return count;
}
var total = 0;
for (var r = 0; r < 10; r++) total += sieve(SIZE);
print(total);
