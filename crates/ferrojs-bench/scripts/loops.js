// Tight numeric loops: nested counters, integer and float arithmetic.
//
// expect: 67743:7190
// small: 100 => 502428:7190
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 30000;
function run(n) {
  var acc = 0;
  var f = 0.5;
  for (var i = 0; i < n; i++) {
    for (var j = 0; j < 100; j++) {
      acc = (acc + i * j) % 1000003;
      f = f * 0.999 + j / 7;
    }
  }
  return acc + ':' + (f | 0);
}
print(run(SIZE));
