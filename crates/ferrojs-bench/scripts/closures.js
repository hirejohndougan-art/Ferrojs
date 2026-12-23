// Closures: creating them, calling them, and captured variables.
//
// expect: 120000
// small: 1000 => 501497
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 200000;
function counter(start) {
  var n = start;
  return {
    inc: function () { n++; return n; },
    get: function () { return n; },
  };
}
function compose(f, g) {
  return function (x) { return f(g(x)); };
}
function run(n) {
  var total = 0;
  var add1 = function (x) { return x + 1; };
  var dbl = function (x) { return x * 2; };
  var h = compose(add1, dbl);
  for (var i = 0; i < n; i++) {
    var c = counter(i);
    c.inc();
    c.inc();
    total = (total + c.get() + h(i)) % 1000003;
  }
  return total;
}
print(run(SIZE));
