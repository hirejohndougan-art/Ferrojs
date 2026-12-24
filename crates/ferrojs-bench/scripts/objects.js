// Constructors, prototype methods and property reads and writes.
//
// expect: 150009:600000:1200000
// small: 1000 => 994988:2000:4000
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 300000;
function Vec(x, y) {
  this.x = x;
  this.y = y;
}
Vec.prototype.add = function (o) {
  return new Vec(this.x + o.x, this.y + o.y);
};
Vec.prototype.scale = function (k) {
  return new Vec(this.x * k, this.y * k);
};
Vec.prototype.dot = function (o) {
  return this.x * o.x + this.y * o.y;
};
function run(n) {
  var p = new Vec(0, 0);
  var v = new Vec(1, 2);
  var s = 0;
  for (var i = 0; i < n; i++) {
    p = p.add(v.scale(i % 5));
    s = (s + p.dot(v)) % 1000003;
  }
  return s + ':' + p.x + ':' + p.y;
}
print(run(SIZE));
