// Fields, initialization order, static blocks, super property access.
var log = '';
function note(s) { log += s + ';'; return s; }

class Base {
  a = note('Base.a');
  static sa = note('Base.sa');
  constructor() { note('Base.ctor:' + this.a); }
  static { note('Base.block'); }
  static sb = note('Base.sb');
}
note('---');
class Derived extends Base {
  b = note('Derived.b:' + this.a);
  [note('key1')] = note('Derived.computed');
  constructor() { note('Derived.before'); super(); note('Derived.after:' + this.b); }
}
note('---');
new Derived();
print(log);

// Computed keys run once, at definition time.
var n = 0;
class Keys { [('k' + ++n)] = n; ['m' + ++n]() { return n; } }
var k1 = new Keys(), k2 = new Keys();
print(n + ' ' + k1.k1 + ' ' + k2.k1 + ' ' + k1.m2());

// Fields shadow accessors on the prototype (they are defined, not set).
var setterRan = false;
class Proto { set f(v) { setterRan = true; } }
class Child extends Proto { f = 'own'; }
var ch = new Child();
print(setterRan + ' ' + ch.f);

// super property get with this as the receiver, set, compound.
class P {
  get who() { return 'P:' + this.tag; }
  greet() { return 'hi ' + this.tag; }
  static sname() { return 'P.' + this.label; }
}
class Q extends P {
  tag = 'q';
  static label = 'Q';
  get who() { return 'Q>' + super.who; }
  greet() { return super.greet() + '!'; }
  bump() { super.count = 1; super.count += 2; super['count'] *= 10; return this.count; }
  static sname() { return 'Q>' + super.sname(); }
  orFill() { super.z ||= 'filled'; super.z &&= this.z + '2'; super.y ??= 3; return this.z + this.y; }
}
var q = new Q();
print(q.who + ' ' + q.greet() + ' ' + q.bump() + ' ' + Q.sname() + ' ' + q.orFill());
print(P.prototype.count === undefined);

// super setter runs with this as the receiver.
class S { set v(x) { this.got = x; } }
class T extends S { put() { super.v = 7; return this.got; } }
print(new T().put());

// super property in a static block and a field.
class U { static base() { return 'U'; } m() { return 'u'; } }
class V extends U {
  static fromBlock;
  static { V.fromBlock = super.base(); }
  fromField = super.m();
}
print(V.fromBlock + ' ' + new V().fromField);

// Class constructor properties.
class X { constructor(a, b) {} }
print(X.length + ' ' + X.name + ' ' + (X.prototype.constructor === X) + ' ' + typeof X.prototype);
X.prototype = {};
print(X.prototype.constructor === X);

// Getter/setter pairs and replacing members.
class Y {
  get p() { return 'get'; }
  set p(v) { this.q = v; }
  static get sp() { return 'sget'; }
}
var y = new Y(); y.p = 5;
print(y.p + ' ' + y.q + ' ' + Y.sp);

// extends null: prototype chain without Object.prototype; super() throws.
class Nul extends null { constructor() { return {made: true}; } }
print(new Nul().made + ' ' + (Nul.prototype.foo === undefined));

// Class name binding is immutable inside the class.
class Imm { static change() { try { Imm = 1; } catch (e) { return e.name; } } }
print(Imm.change() + ' ' + typeof Imm);
var Outer = class Inner { static change() { try { Inner = 1; } catch (e) { return e.name; } } };
print(Outer.change());
// The outer binding of a declaration can change; the inner one doesn't.
class Keep { static me() { return Keep; } }
var Saved = Keep;
Keep = null;
print(Saved.me() === Saved);

// new.target in constructors and field initializers.
class NT { t = new.target; constructor() { this.c = new.target === NT; } }
class NT2 extends NT {}
var nt = new NT(), nt2 = new NT2();
print(nt.c + ' ' + nt.t + ' ' + (new NT2().c));

// Anonymous classes are named by bindings and properties.
let Anon = class {};
const Anon2 = class { static n = this.name; };
var o = { prop: class {} };
print(Anon.name + ' ' + Anon2.n + ' ' + o.prop.name);
let fe = function () {}, ar = () => 0;
print(fe.name + ' ' + ar.name);

// Accessing this before super() and returning without super().
class E1 extends Base { constructor() { try { this.x = 1; } catch (e) { note('caught ' + e.name); } super(); } }
log = ''; new E1(); print(log);
class E2 extends Base { constructor() { return undefined; } }
try { new E2(); } catch (e) { print('E2 ' + e.name); }
class E3 extends Base { constructor() { try { return 1; } finally { note('fin'); } } }
try { new E3(); } catch (e) { print('E3 ' + e.name); }
class E4 extends Base { constructor() { try { return; } catch (e) { print('wrong'); } } }
try { new E4(); } catch (e) { print('E4 ' + e.name); }
