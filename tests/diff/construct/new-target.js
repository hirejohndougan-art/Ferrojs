// new.target (ECMA-262 §13.3.12) in plain functions, arrows, classes,
// derived classes, bound functions and eval-free nesting.
const say = (...a) => print(a.join(' '));
const kind = (v) => (v === undefined ? 'undefined' : typeof v === 'function' ? (v.name || 'anon') : typeof v);

// Plain functions: undefined on a call, the function itself under `new`.
function F() { return { nt: kind(new.target), same: new.target === F }; }
const fc = F();
const fn = new F();
say('call', fc.nt, fc.same);
say('new', fn.nt, fn.same);

// Methods called as functions see undefined.
const holder = { m() { return kind(new.target); } };
say('method call', holder.m());

// A function declared inside has its own new.target.
function Wrap() {
  function inner() { return kind(new.target); }
  return { call: inner(), make: new inner() instanceof inner };
}
const w = new Wrap();
say('inner function', w.call, w.make);

// Classes: new.target is the class actually named by `new`.
class Base {
  constructor() { this.nt = new.target; this.ntName = new.target.name; }
}
class Mid extends Base {}
class Leaf extends Mid {
  constructor() { super(); this.leafSees = new.target === Leaf; }
}
const bb = new Base();
const mm = new Mid();
const ll = new Leaf();
say('base', bb.ntName, bb.nt === Base);
say('implicit derived', mm.ntName, mm.nt === Mid);
say('explicit derived', ll.ntName, ll.leafSees);

// The prototype comes from new.target, so the object is a Leaf.
say('proto from new.target', Object.getPrototypeOf(ll) === Leaf.prototype, ll instanceof Mid);

// Abstract-class pattern.
class Shape {
  constructor() {
    if (new.target === Shape) throw new TypeError('abstract');
    this.kind = new.target.name;
  }
}
class Circle extends Shape {}
try { new Shape(); } catch (e) { say('abstract', e.name); }
say('concrete', new Circle().kind);

// Calling a function both ways from one helper.
function Dual(x) {
  if (!new.target) return new Dual(x * 2);
  this.x = x;
}
say('dual', Dual(3).x, new Dual(3).x, Dual(1) instanceof Dual);

// Bound functions: new.target is the target, not the bound function.
function Target(a, b) { this.sum = a + b; this.isTarget = new.target === Target; }
const Bound = Target.bind(null, 10);
const bo = new Bound(5);
say('bound', bo.sum, bo.isTarget, bo instanceof Target, bo instanceof Bound);

// Bound twice.
const Bound2 = Bound.bind(null, 1);
const bo2 = new Bound2();
say('bound twice', bo2.sum, bo2.isTarget);

// A bound class.
class Pt { constructor(x, y) { this.x = x; this.y = y; this.nt = new.target === Pt; } }
const BP = Pt.bind(null, 7);
const bp = new BP(8);
say('bound class', bp.x, bp.y, bp.nt, bp instanceof Pt);
try { BP(1); } catch (e) { say('bound class call', e.name); }

// new.target inside a static block and a static method.
let staticSeen;
class Stat {
  static { staticSeen = kind(new.target); }
  static m() { return kind(new.target); }
}
say('static', staticSeen, Stat.m());

// new.target in a field initializer is undefined (it runs like a method).
class Fielded { f = new.target; }
say('field initializer', kind(new Fielded().f));

// Through a generator body created by `new`-less call: undefined.
function* gen() { yield kind(new.target); }
say('generator', gen().next().value);

// Through an async function: undefined, read before and after await.
async function af() {
  const before = kind(new.target);
  await null;
  return before + '/' + kind(new.target);
}
af().then((v) => say('async', v));
