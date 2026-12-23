// Constructors, prototypes, `in`/`instanceof` errors, loose equality and
// number printing, limited to what main supports (side task, D-128).
try { 'a' in 'abc'; } catch (e) { print(e.name); }
try { ({}) instanceof 3; } catch (e) { print(e.name); }
try { ({}) instanceof {}; } catch (e) { print(e.name); }
print('\uD83D\uDE00' < '\uFFFF'); print('a\u0000' > 'a'); print('Z' < 'a');
print('abc'.length + '\u00e9'.length + '\uD83D\uDE00'.length);
let str = ''; for (let i = 0; i < 1000; i++) str += i % 10; print(str.length); print(str === str + '');
let s3 = 'x'; for (let i = 0; i < 10; i++) s3 = s3 + s3; print(s3.length);
function Ctor(v) { this.v = v; } Ctor.prototype.get = function () { return this.v; };
const inst = new Ctor(9); print(inst.get()); print(inst instanceof Ctor); print('v' in inst); print('get' in inst);
function Ret() { this.a = 1; return { b: 2 }; } print(new Ret().b + ' ' + new Ret().a);
function RetP() { this.a = 1; return 5; } print(new RetP().a);
print(typeof new Ctor(1)); print(typeof Ctor.prototype); print(Ctor.prototype.constructor === Ctor);
print(Ctor.length); print(params.length); function params(a, b, c = 1, d) {}
print(Ctor.name); print((() => {}).name);
const ob2 = { m() { return this === ob2; } }; print(ob2.m());
print(0 == null); print('' == 0); print('0' == false); print(' \t\n' == 0); print(null == false);
print(NaN !== NaN); print(Infinity - Infinity); print(-Infinity * 0);
print(-1e-7); print(1/3*3); print(9.95 * 100); print(2**31 * 2); print(-0 + '');
