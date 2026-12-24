// Floating-point simulation over objects (the n-body pattern), with a
// hand-written square root: FerroJS has no Math yet.
//
// expect: 76080:3905759
// small: 100 => 809:4637734
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 20000;
function sqrt(x) {
  if (x === 0) return 0;
  var g = x > 1 ? x / 2 : 1;
  for (var k = 0; k < 20; k++) g = 0.5 * (g + x / g);
  return g;
}
function Body(x, y, z, vx, vy, vz, m) {
  this.x = x; this.y = y; this.z = z;
  this.vx = vx; this.vy = vy; this.vz = vz;
  this.m = m;
}
function run(steps) {
  var b = {};
  b[0] = new Body(0, 0, 0, 0, 0, 0, 39.47);
  b[1] = new Body(4.84, -1.16, -0.10, 0.60, 2.81, -0.02, 0.037);
  b[2] = new Body(8.34, 4.12, -0.40, -1.01, 1.82, 0.008, 0.011);
  b[3] = new Body(12.89, -15.11, -0.22, 1.08, 0.86, -0.01, 0.0017);
  b[4] = new Body(15.37, -25.91, 0.17, 0.97, 0.59, -0.03, 0.002);
  var n = 5, dt = 0.01;
  for (var s = 0; s < steps; s++) {
    for (var i = 0; i < n; i++) {
      var bi = b[i];
      for (var j = i + 1; j < n; j++) {
        var bj = b[j];
        var dx = bi.x - bj.x, dy = bi.y - bj.y, dz = bi.z - bj.z;
        var d2 = dx * dx + dy * dy + dz * dz;
        var mag = dt / (d2 * sqrt(d2));
        bi.vx -= dx * bj.m * mag; bi.vy -= dy * bj.m * mag; bi.vz -= dz * bj.m * mag;
        bj.vx += dx * bi.m * mag; bj.vy += dy * bi.m * mag; bj.vz += dz * bi.m * mag;
      }
    }
    for (var k = 0; k < n; k++) {
      var bk = b[k];
      bk.x += dt * bk.vx; bk.y += dt * bk.vy; bk.z += dt * bk.vz;
    }
  }
  return (b[0].x * 1e6 | 0) + ':' + (b[1].x * 1e6 | 0);
}
print(run(SIZE));
