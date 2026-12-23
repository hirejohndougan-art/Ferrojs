// Integer bit operations: an xorshift generator and a table-driven CRC-32.
//
// expect: 1747902034:2318261108
// small: 5000 => 2761067511:2562983138
var SIZE = typeof BENCH_SIZE === 'number' ? BENCH_SIZE : 1000000;
function makeTable() {
  var t = {};
  for (var n = 0; n < 256; n++) {
    var c = n;
    for (var k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c;
  }
  return t;
}
function run(n) {
  var table = makeTable();
  var x = 2463534242;
  var crc = -1;
  for (var i = 0; i < n; i++) {
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    crc = table[(crc ^ x) & 0xff] ^ (crc >>> 8);
  }
  return ((crc ^ -1) >>> 0) + ':' + (x >>> 0);
}
print(run(SIZE));
