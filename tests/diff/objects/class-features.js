function p(a, b, c, d, e, f, g, h) {
  var s = '' + a;
  if (b !== undefined) s += ' ' + b; if (c !== undefined) s += ' ' + c; if (d !== undefined) s += ' ' + d;
  if (e !== undefined) s += ' ' + e; if (f !== undefined) s += ' ' + f; if (g !== undefined) s += ' ' + g; if (h !== undefined) s += ' ' + h;
  print(s);
}
class A {
  x = 1;
  static s = 'S';
  constructor(y) { this.y = y; }
  m() { return this.x + this.y; }
  get g() { return 'g' + this.y; }
  set g(v) { this.y = v; }
  static sm() { return A.s; }
}
var a = new A(2);
p(a.m(), a.g, A.sm(), typeof A, a instanceof A, A.name, A.length);
a.g = 5; p(a.y);
class B extends A {
  z = 3;
  constructor() { super(10); this.w = 4; }
  m() { return super.m() * 2; }
  static sm() { return 'B' + super.sm(); }
}
var b = new B();
p(b.m(), b.x, b.y, b.z, b.w, B.sm(), b instanceof A, b.g);
class C extends B {}
var c = new C();
p(c.m(), c.z, c.constructor === C);
try { A(); } catch (e) { p(e.name); }
class D extends A { constructor() { } }
try { new D(); } catch (e) { p(e.name); }
class E extends A { constructor() { return 1; } }
try { new E(); } catch (e) { p(e.name); }
class F extends A { constructor() { super(); super(); } }
try { new F(); } catch (e) { p(e.name); }
class F2 extends A { constructor() { this.q = 1; super(); } }
try { new F2(); } catch (e) { p(e.name); }
class F3 extends A { constructor() { return {o: 1}; } }
p(new F3().o);
class F4 extends A { constructor() { super(1); return undefined; } }
p(new F4().y);
var K = class Named { who() { return Named.name; } };
p(new K().who(), K.name);
class G { static { G.init = this === G; } static t = this.init; }
p(G.init, G.t);
class H { ['a' + 'b']() { return 1; } static ['c' + 1] = 7; ['k'] = 'v'; }
p(new H().ab(), H.ab, H.c1, new H().k, H.prototype.ab.name);
class Err extends Error { constructor(m) { super(m); this.extra = 1; } }
var er = new Err('boom'); p(er.message, er instanceof Error, er instanceof Err, er.extra);
class N extends null {}
try { new N(); } catch (e) { p(e.name); }
try { class X extends 5 {} } catch (e) { p(e.name); }
try { class Y extends C { static ['proto' + 'type']() {} } } catch (e) { p(e.name); }
p(typeof class {}, (class {}).name, (class Q {}).name);
var obj = { k: class {} }; p(obj.k.name);
class S1 { static f = function () {}; g = () => 1; }
p(S1.f.name, new S1().g.name);
class S2 { m() { return 'S2'; } }
class S3 extends S2 { m() { var x = super.m; return x.call === undefined; } n() { super.v = 5; return this.v; } }
p(new S3().n());
class T { constructor(a = this.k) { this.a = a; } k = 9; }
p(new T().a);
class Cnt { static n = 0; constructor() { Cnt.n++; } }
new Cnt(); new Cnt(); p(Cnt.n);
function outer() { let v = 'cap'; class I { f = v; } return new I().f; }
p(outer());
class Dupe { m() { return 1; } m() { return 2; } }
p(new Dupe().m());
try { let L = class { static who = L; }; } catch (e) { p('tdz', e.name); }

class Self { static me = Self; }
p(Self.me === Self);
try { class Z { [Z] = 1; } } catch (e) { p(e.name); }

