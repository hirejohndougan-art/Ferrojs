// Arrow functions inside constructors: new.target and super() reach the
// enclosing function (ECMA-262 §10.2.1.1 lexical this/new.target).
// FerroJS's compiler doesn't accept these forms yet ("`new.target` in
// arrows", "super calls" in arrows), so the diff run skips this file until
// it does; then it must match Node like any other file.
const say = (...a) => print(a.join(' '));
const kind = (v) => (v === undefined ? 'undefined' : typeof v === 'function' ? (v.name || 'anon') : typeof v);

// Arrows take new.target from the enclosing function.
function Outer() {
  const inner = () => kind(new.target);
  const nested = () => () => new.target === Outer;
  return { a: inner(), b: nested()() };
}
const oc = Outer();
const on = new Outer();
say('arrow in call', oc.a, oc.b);
say('arrow in new', on.a, on.b);

// An arrow kept after construction still answers the constructor.
function Keeper() { this.get = () => new.target; }
const keeper = new Keeper();
say('kept arrow', keeper.get() === Keeper);

// An arrow in a field initializer sees the initializer's undefined.
class Fielded { g = (() => new.target)(); }
say('arrow in field initializer', kind(new Fielded().g));

// An arrow in a derived constructor, before and after super().
class Base { constructor() { this.b = 1; } }
class Derived extends Base {
  constructor() {
    const nt = () => new.target;
    const early = nt() === Derived;
    super();
    this.early = early;
    this.late = nt() === Derived;
  }
}
const d = new Derived();
say('arrow in derived', d.early, d.late, d.b);

// super() called from an arrow binds the constructor's `this`.
class A { constructor(x) { this.x = x; } }
class B extends A { constructor() { const s = () => super(3); s(); this.after = this.x; } }
say('super in arrow', new B().after);

// Calling the arrow's super() twice throws, and the arrow sees `this` after.
class C extends A {
  constructor() {
    const s = (v) => super(v);
    s(1);
    let err = 'none';
    try { s(2); } catch (e) { err = e.name; }
    this.err = err;
  }
}
const c = new C();
say('super twice in arrow', c.err, c.x);

// super() in a nested arrow, then `this` from an outer arrow.
class E extends A {
  constructor() {
    const self = () => this;
    (() => (() => super(9))())();
    this.same = self() === this;
  }
}
const e = new E();
say('nested arrow super', e.x, e.same);
