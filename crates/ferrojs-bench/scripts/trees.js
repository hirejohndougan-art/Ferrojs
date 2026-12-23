// Allocation and garbage collection: build and walk binary trees.
//
// expect: 3123888:32767
// small: 6 => 4016:127
function Node(left, right) {
  this.left = left;
  this.right = right;
}
function make(depth) {
  if (depth === 0) return new Node(null, null);
  return new Node(make(depth - 1), make(depth - 1));
}
function check(node) {
  if (node.left === null) return 1;
  return 1 + check(node.left) + check(node.right);
}
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 14;
var longLived = make(SIZE);
var total = 0;
for (var d = 4; d <= SIZE; d += 2) {
  var iterations = 1 << (SIZE - d + 4);
  for (var i = 0; i < iterations; i++) total += check(make(d));
}
print(total + ':' + check(longLived));
