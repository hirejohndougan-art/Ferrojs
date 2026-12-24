// Compound, logical and nullish assignment, bitwise and shift edge
// cases, exponent associativity, comparisons (side task, D-128).
let a = 5; a **= 2; print(a);
let b = 7; b &= 3; b |= 8; b ^= 1; b <<= 2; b >>= 1; b >>>= 1; print(b);
let c = null; c ??= 4; print(c);
let d = 0; d ||= 9; print(d);
let e = 1; e &&= 'x'; print(e);
print(null ?? 'dflt');
print(0 ?? 'dflt');
const o = { p: { q: 3 } };
print((1, 2, 3));
print(void 0);
print(typeof undeclared);
const t = { k: 1 }; print(delete t.k); print('k' in t);
print(2 ** 3 ** 2);
print((-2) ** 2);
let i = 0; print(i++ + ++i); print(i--); print(--i);
print(true ? 'y' : 'n');
print(1 < 2 < 3); print(3 > 2 > 1);
print('a' < 'b' && 'B' < 'a');
print(-'3'); print(+true); print(~'7'); print(!0);
print(1 << 32); print(1 << 33); print(-1 >>> 0); print(2147483648 | 0);
print(5.7 | 0); print(-5.7 | 0); print(NaN | 0); print(Infinity | 0);
label: { print('in'); break label; print('no'); }
print(`t${1+1}x${'y'}`);
print(1 + - + + + - + 1);
print('3' * '4' + '5');
print(null >= 0); print(null > 0); print(undefined == 0);
print(0.1 * 3); print(1e300 * 1e10); print(-0 === 0);
print(7 % -3); print(-7 % -3); print(5.5 % 2);
