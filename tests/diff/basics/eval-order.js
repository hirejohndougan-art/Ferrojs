// Operand evaluation order, short-circuiting, update expressions,
// finally/labels/switch completions, number printing (side task, D-128).
let log = '';
function f(tag, v) { log += tag; return v; }
const o = { a: 1, b: 2 };
o[f('k', 'a')] += f('v', 10); print(log + ' ' + o.a); log = '';
f('l', 1) + f('r', 2) * f('m', 3); print(log); log = '';
f('a', 0) && f('b', 1); print(log); log = '';
f('a', 1) || f('b', 1); print(log); log = '';
f('a', null) ?? f('b', 1); print(log); log = '';
f('c', true) ? f('t', 1) : f('e', 2); print(log); log = '';
let x = 1; x = x++ + x; print(x);
let y = 1; y += y++ ; print(y);
let z = 2; z = (z = 3) + z; print(z);
let k = 0; const obj = {}; obj[k++] = k++; print(k + ' ' + obj[0]);
var u; print(u = 5, u);
print(typeof typeof 1);
print(!!function () {});
print(1 + null + 'x' + null + 1);
print(-'');
print('2' ** '3'); print('8' >> '1'); print('8' >>> 1);
print(0 === -0); print(1 / (0 * -1));
print(10 / 3 | 0);
let cnt = 0; while (true) { if (++cnt > 4) break; } print(cnt);
function g() { try { return 'try'; } finally { log += 'F'; } } print(g() + log); log = '';
function h() { for (let i = 0; i < 5; i++) { try { if (i === 2) return i; } finally { log += i; } } } print(h() + ' ' + log); log='';
function m() { try { throw 1; } catch (e) { return 'c' + e; } finally { log += 'F2'; } } print(m() + log); log='';
function n2() { try { return 1; } finally { return 2; } } print(n2());
lbl: for (let i = 0; i < 3; i++) { try { continue lbl; } finally { log += 'x'; } } print(log); log = '';
switch (3) { case 1: print('one'); case 3: print('three'); case 4: print('four'); break; default: print('d'); }
switch ('a') { default: print('def'); case 'b': print('b'); }
print(0.1 + 0.7); print(1.005 * 1000); print(123.456e5); print(5e-324); print(1.7976931348623157e308);
print(2**53 + 1); print(-(2**31)); print((2**32) | 0); print(4294967296.5 >>> 0);
print(~~-1.9); print(-1.9 >> 0);
