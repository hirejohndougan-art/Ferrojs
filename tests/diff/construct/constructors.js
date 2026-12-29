// What can be constructed and what can't (ECMA-262 IsConstructor), `new`
// syntax and precedence, argument evaluation order, the prototype
// lookup, and `this`/super() rules in derived constructors.
const say = (...a) => print(a.join(' '));
const tryNew = (label, f) => {
  try { const v = f(); say(label, 'ok', typeof v); } catch (e) { say(label, e.name); }
};

// Things with no [[Construct]].
tryNew('arrow', () => new (() => {})());
tryNew('async arrow', () => new (async () => {})());
tryNew('method', () => new ({ m() {} }).m());
tryNew('getter function', () => {
  const g = Object.getOwnPropertyDescriptor({ get x() { return 1; } }, 'x').get;
  return new g();
});
tryNew('class method', () => new (class { m() {} }).prototype.m());
tryNew('static method', () => new (class { static s() {} }).s());
tryNew('generator', () => new (function* () {})());
tryNew('async function', () => new (async function () {})());
tryNew('built-in method', () => new Math.max());
tryNew('Symbol', () => new Symbol());
tryNew('number', () => new (1)());
tryNew('object', () => new ({})());
tryNew('undefined', () => new (undefined)());
tryNew('bound arrow', () => new ((() => {}).bind(null))());

// Things that construct.
tryNew('function expression', () => new (function () {})());
tryNew('class expression', () => new (class {})());
tryNew('Object', () => new Object());
tryNew('Array', () => new Array(3));
tryNew('Error', () => new Error('x'));
tryNew('bind result', () => new ((function () {}).bind.call(function () {}, null))());

// Classes must be constructed.
tryNew('class call', () => (class K {})());
tryNew('derived class call', () => { class A {} class B extends A {} return B(); });
tryNew('class via call', () => (class {}).call({}));

// Error constructors work with and without new.
say('Error without new', Error('m') instanceof Error, TypeError('m').name, RangeError('m') instanceof Error);

// Primitive constructors: without new they convert, with new they wrap.
say('Number', typeof Number('5'), typeof new Number('5'), Number('5') === 5);
say('String', typeof String(1), typeof new String(1), new String('ab').length);
say('Boolean', typeof Boolean(0), typeof new Boolean(0), !!new Boolean(false));
say('Object of primitive', typeof Object(1), typeof new Object('s'), Object(null) instanceof Object);
say('Array without new', Array(2).length, Array(1, 2).length, Array.isArray(Array()));

// `new` precedence.
function Mk() { this.v = 'inst'; }
Mk.prototype.m = function () { return 'proto method'; };
const ns = { Mk };
say('member then new', new ns.Mk().v);
say('new then member', new Mk().m());
say('new without parens', new Mk instanceof Mk, (new Mk).v);
function Factory() { return Mk; }
say('call then new', new (Factory())().v);
say('new of call result without parens', typeof new Factory(), new Factory() === Mk);
say('computed member', new ns['Mk']().v);
const deep = { a: { b: { C: function C() { this.c = 1; } } } };
say('deep member', new deep.a.b.C().c);
say('new new', new new Factory()().v, new new Factory() instanceof Mk);

// Argument evaluation order: callee, then arguments left to right, then
// the IsConstructor check.
const log = [];
const getCallee = () => { log.push('callee'); return 5; };
const arg = (n) => { log.push('arg' + n); return n; };
try { new (getCallee())(arg(1), arg(2)); } catch (e) { log.push(e.name); }
say('order with non-constructor', log.join(','));
log.length = 0;
const obj = { get C() { log.push('get C'); return function () { log.push('body'); }; } };
new obj.C(arg(1), arg(2));
say('order with getter', log.join(','));

// Spread arguments.
function Sum(...xs) { this.s = xs.reduce((a, b) => a + b, 0); this.n = arguments.length; }
const parts = [1, 2, 3];
say('spread', new Sum(...parts).s, new Sum(0, ...parts, 4).n, new Sum(...'12').s);

// The prototype is read from the constructor at construction time.
function Proto() {}
const p1 = new Proto();
Proto.prototype = { tag: 'replaced' };
const p2 = new Proto();
say('prototype read late', p1.tag, p2.tag, p1 instanceof Proto, p2 instanceof Proto);
Proto.prototype = 7;
const p3 = new Proto();
say('non-object prototype', Object.getPrototypeOf(p3) === Object.prototype);
Proto.prototype = null;
say('null prototype', Object.getPrototypeOf(new Proto()) === Object.prototype);

// Derived constructors: `this` before super() throws ReferenceError.
class A { constructor(x) { this.x = x; } }
const tryDerived = (label, body) => {
  try { say(label, body()); } catch (e) { say(label, e.name); }
};
tryDerived('this before super', () => {
  class B extends A { constructor() { this.y = 1; super(1); } }
  return new B().y;
});
tryDerived('super twice', () => {
  class B extends A { constructor() { super(1); super(2); } }
  return new B();
});
tryDerived('super twice, second effects', () => {
  let count = 0;
  class Counting { constructor() { count++; } }
  class B extends Counting { constructor() { super(); try { super(); } catch (e) { return { e: e.name, count }; } } }
  const r = new B();
  return r.e + ' ' + r.count;
});
tryDerived('this in arrow before super', () => {
  class B extends A { constructor() { const t = () => this; try { t(); } catch (e) { super(4); return { e: e.name, x: t().x }; } } }
  const r = new B();
  return r.e + ' ' + r.x;
});
tryDerived('super arguments before check', () => {
  const steps = [];
  class B extends A { constructor() { super(steps.push('arg')); super(steps.push('arg2')); } }
  try { new B(); } catch (e) { steps.push(e.name); }
  return steps.join(',');
});

// extends null: constructing without returning an object throws.
tryDerived('extends null', () => {
  class N extends null {}
  return new N();
});
tryDerived('extends null returning object', () => {
  class N extends null { constructor() { return Object.create(N.prototype); } }
  const n = new N();
  return (n instanceof N) + ' ' + (Object.getPrototypeOf(N.prototype) === null);
});

// The heritage is read when the class is defined, super() calls the
// [[Prototype]] of the constructor at call time.
class X { constructor() { this.from = 'X'; } }
class Y { constructor() { this.from = 'Y'; } }
class Z extends X { constructor() { super(); } }
Object.setPrototypeOf(Z, Y);
const z = new Z();
say('super follows [[Prototype]]', z.from, z instanceof Z, z instanceof X, z instanceof Y);
Object.setPrototypeOf(Z, (() => {}));
tryDerived('super to non-constructor', () => new Z());

// Built-in subclasses keep their behaviour.
class MyErr extends TypeError {
  constructor(m) { super(m); this.extra = 1; }
}
const me = new MyErr('boom');
say('Error subclass', me instanceof MyErr, me instanceof TypeError, me instanceof Error, me.name, me.extra);
class MyArr extends Array {}
const ma = new MyArr();
ma.push(1, 2);
say('Array subclass', ma.length, Array.isArray(ma), ma instanceof MyArr);
class MyObj extends Object { constructor() { super(); this.o = 1; } }
say('Object subclass', new MyObj().o, new MyObj() instanceof MyObj);

// The `constructor` property and instanceof agree after construction.
class Q {}
const q = new Q();
say('constructor property', q.constructor === Q, Q.prototype.constructor === Q);
function R() {}
say('function constructor property', new R().constructor === R);
