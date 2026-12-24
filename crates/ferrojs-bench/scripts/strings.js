// String building with +=, indexing one character at a time, comparison.
//
// expect: 20100
// small: 2 => 402
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 100;
function run(rounds) {
  var hits = 0;
  for (var r = 0; r < rounds; r++) {
    var s = '';
    for (var i = 0; i < 2000; i++) s += String(i % 10);
    for (var j = 0; j < s.length; j++) {
      if (s[j] === '7') hits++;
    }
    if (s < 'z') hits++;
  }
  return hits;
}
print(run(SIZE));
