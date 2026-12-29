// What a constructor returns (ECMA-262 §10.2.2 [[Construct]]): base
// constructors drop non-object results; derived constructors accept only
// an object or undefined, and undefined needs an initialized `this`.
const say = (...a) => print(a.join(' '));
const tryIt = (label, f) => {
  try { say(label, f()); } catch (e) { say(label, 'throws', e.name); }
};

// Base functions.
function RetNum() { this.a = 1; return 42; }
function RetStr() { this.a = 2; return 'str'; }
function RetNull() { this.a = 3; return null; }
function RetUndef() { this.a = 4; return undefined; }
function RetObj() { this.a = 5; return { b: 6 }; }
function RetFn() { this.a = 7; return function named() {}; }
function RetArr() { return [1, 2]; }
function RetSym() { this.a = 8; return Symbol('s'); }
function RetBool() { this.a = 9; return false; }
say('number dropped', new RetNum().a);
say('string dropped', new RetStr().a);
say('null dropped', new RetNull().a);
say('undefined dropped', new RetUndef().a);
say('object kept', new RetObj().a, new RetObj().b, new RetObj() instanceof RetObj);
say('function kept', new RetFn().name, typeof new RetFn());
say('array kept', Array.isArray(new RetArr()), new RetArr().length);
say('symbol dropped', new RetSym().a);
say('boolean dropped', new RetBool().a);

// Wrapper objects count as objects.
function RetWrap() { this.a = 1; return new Number(5); }
const rw = new RetWrap();
say('wrapper kept', typeof rw, rw + 1, rw.a);

// Returning `this` explicitly, or another instance.
function Self() { this.k = 'self'; return this; }
say('this returned', new Self().k, new Self() instanceof Self);
const shared = { shared: true };
function Shared() { return shared; }
say('same object twice', new Shared() === new Shared());

// Base class constructors.
class CNum { constructor() { this.a = 1; return 1; } }
class CObj { constructor() { return { alt: true }; } }
class CUndef { constructor() { this.a = 2; return; } }
say('class number dropped', new CNum().a, new CNum() instanceof CNum);
say('class object kept', new CObj().alt, new CObj() instanceof CObj);
say('class bare return', new CUndef().a);

// Derived class constructors.
class P { constructor() { this.p = 'P'; } }
tryIt('derived returns object', () => {
  class D extends P { constructor() { super(); return { d: 1 }; } }
  const o = new D();
  return o.d + ' ' + (o instanceof D) + ' ' + (o.p === undefined);
});
tryIt('derived returns object without super', () => {
  class D extends P { constructor() { return { d: 2 }; } }
  return new D().d;
});
tryIt('derived returns undefined after super', () => {
  class D extends P { constructor() { super(); return undefined; } }
  return new D().p;
});
tryIt('derived returns undefined without super', () => {
  class D extends P { constructor() { return undefined; } }
  return new D();
});
tryIt('derived falls off without super', () => {
  class D extends P { constructor() {} }
  return new D();
});
tryIt('derived returns number', () => {
  class D extends P { constructor() { super(); return 1; } }
  return new D();
});
tryIt('derived returns null', () => {
  class D extends P { constructor() { super(); return null; } }
  return new D();
});
tryIt('derived returns string without super', () => {
  class D extends P { constructor() { return 's'; } }
  return new D();
});

// A derived constructor's returned object replaces `this` for subclasses too.
class Swap { constructor() { return { swapped: true }; } }
class AfterSwap extends Swap {
  constructor() { super(); this.added = 'yes'; }
}
const as = new AfterSwap();
say('super returns object', as.swapped, as.added, as instanceof AfterSwap);

// Fields are installed on the object super() returned.
class FieldOnSwap extends Swap { f = 'field'; }
const fs = new FieldOnSwap();
say('fields on returned object', fs.swapped, fs.f, Object.keys(fs).join(','));

// The return value is read after finally blocks run.
function Fin() {
  try { return 1; } finally { this.f = 'finally'; }
}
say('finally then primitive', new Fin().f);
function FinObj() {
  try { return { x: 1 }; } finally { this.never = true; }
}
const fo = new FinObj();
say('finally then object', fo.x, fo.never);

// Derived: finally may run with `this` uninitialized, then return an object.
tryIt('derived finally object', () => {
  class D extends P {
    constructor() { try { return; } finally { return { fin: 1 }; } }
  }
  return new D().fin;
});

// Errors from a derived constructor's `this` check happen after the body.
const order = [];
tryIt('check after body', () => {
  class D extends P { constructor() { order.push('body'); return 5; } }
  try { return new D(); } finally { order.push('after'); }
});
say('order', order.join(','));
