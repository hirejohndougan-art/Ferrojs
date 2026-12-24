// StringToNumber edge cases: which whitespace is trimmed, and
// non-decimal literals rounded once to the nearest Number.
print(+'\u0085');
print(+'1\u0085');
print(+'\u180e1');
print(+'\u200b1');
print(+'\u16801\u3000');
print(+'\u2000\u200a7\u202f\u205f');
print(+'\ufeff\u00a08\u2028\u2029');
print(+'0x1fffffffffffff1');
print(+'0x20000000000001');
print(+'0x20000000000003');
print(+'0x200000000000010000000000000000000000000000000000000001');
print(+'0b11111111111111111111111111111111111111111111111111111111');
print(+'0o7777777777777777777777');
print(+'0xfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff');
print(+'-0x10');
print(1 / +'-0');
