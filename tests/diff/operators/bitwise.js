// Bitwise and shift operators: ToInt32 / ToUint32 wrapping, shift counts
// masked to five bits, and the operand coercions they apply.
function show(label, v) {
  print(label + ' ' + v);
}

show('and', 0xff & 0x0f);
show('or', 0xf0 | 0x0f);
show('xor', 0xff ^ 0x0f);
show('not', ~5);
show('not neg', ~-1);
show('not big', ~4294967295);
show('not frac', ~3.7);
show('not nan', ~NaN);
show('not inf', ~Infinity);

show('shl', 1 << 4);
show('shl 31', 1 << 31);
show('shl 32', 1 << 32);
show('shl 33', 1 << 33);
show('shl neg count', 1 << -1);
show('sar', -16 >> 2);
show('sar 31', -1 >> 31);
show('sar 32', 256 >> 32);
show('shr', -1 >>> 0);
show('shr 28', -1 >>> 28);
show('shr pos', 16 >>> 2);
show('shr 32', -8 >>> 32);

show('wrap high', 4294967296 | 0);
show('wrap 2^31', 2147483648 | 0);
show('wrap neg', -2147483649 | 0);
show('wrap big', 1e20 | 0);
show('wrap frac', -7.9 | 0);
show('wrap -0', (-0 | 0) === 0);
show('uint frac', -1.5 >>> 0);

show('str', '12' & '10');
show('hex str', '0x10' | 0);
show('bool', true << 3);
show('null', null | 7);
show('undef', undefined | 7);
show('nan str', 'abc' | 0);

var x = 5;
x &= 3;
show('and=', x);
x |= 8;
show('or=', x);
x ^= 15;
show('xor=', x);
x <<= 3;
show('shl=', x);
x >>= 1;
show('sar=', x);
x = -x;
x >>>= 28;
show('shr=', x);

// Precedence: shifts bind tighter than comparisons, & tighter than ^, ^
// tighter than |.
show('prec 1', 1 | 2 ^ 3 & 4);
show('prec 2', 1 << 2 + 1);
show('prec 3', 8 >> 1 < 5);
show('prec 4', (5 & 1) === 1);

var bits = 0;
for (var i = 0; i < 32; i += 3) {
  bits |= 1 << i;
}
show('loop', bits);
var count = 0;
var v = bits;
while (v !== 0) {
  v &= v - 1;
  count++;
}
show('popcount', count);
