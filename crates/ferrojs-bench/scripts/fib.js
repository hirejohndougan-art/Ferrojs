// Recursive calls: plain function calls, comparisons and integer adds.
//
// expect: 832040
// small: 15 => 610
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 30;
function fib(n) {
  if (n < 2) return n;
  return fib(n - 1) + fib(n - 2);
}
print(fib(SIZE));
