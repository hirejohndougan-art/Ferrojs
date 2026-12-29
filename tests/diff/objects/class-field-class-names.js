// Class expressions with names inside field initializers (instance and
// static). The initializer runs in its own synthetic function, so the
// inner name must live in the class environment even when nothing refers
// to it (found by the gen_features fuzz target: the compiler panicked).
class A {
  f = class B {};
  g = (class C { static n = C.name; }).n;
  static s = class D { m() { return D.name; } };
  static t = (class {}).name;
}
const a = new A();
print(a.f.name);
print(a.g);
print(new A.s().m());
print(JSON.stringify(A.t));
print(new (class K { f = new (class K {})(); })().f instanceof Object);
class E { f = class F extends E { g = class G {}; }; }
print(new (new E().f)().g.name);
try {
  new (class { f = [class H { [H] = 1; }]; })();
} catch (e) {
  print(e.name);
}
let made = 0;
class Count { f = (made++, class Inner {}); }
new Count();
new Count();
print(made + ' ' + (new Count().f === new Count().f));
