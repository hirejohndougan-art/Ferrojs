// What `extends` accepts, when the heritage is evaluated, and classes
// built on plain constructor functions and on built-ins.
function p() { var s = []; for (var i = 0; i < arguments.length; i++) s.push(String(arguments[i])); print(s.join(' ')); }
function Old(x) { this.x = x; }
Old.prototype.hello = function () { return 'old ' + this.x; };
Old.staticOld = 'so';
class New extends Old {
  constructor() { super('n'); }
  hello() { return super.hello() + '!'; }
}
var n = new New();
p(n.hello(), n instanceof Old, New.staticOld, Object.getPrototypeOf(New) === Old);
// Heritage evaluated once, before the body; computed keys after it.
var log = [];
function base() { log.push('heritage'); return class { b() { return 'b'; } }; }
class H extends base() { [(log.push('key'), 'k')]() {} static [(log.push('skey'), 's')] = log.push('sval'); }
p(log.join(','));
p(new H().b());
// Heritage values that are rejected.
function tryExtends(label, mk) {
  try { mk(); p(label, 'ok'); } catch (e) { p(label, e.name); }
}
tryExtends('number', function () { return class extends 1 {}; });
tryExtends('object', function () { return class extends {} {}; });
tryExtends('arrow', function () { return class extends (() => {}) {}; });
tryExtends('method', function () { return class extends ({ m() {} }).m {}; });
tryExtends('bad proto', function () { function F() {} F.prototype = 3; return class extends F {}; });
tryExtends('null proto', function () { function F() {} F.prototype = null; return class extends F {}; });
tryExtends('undefined', function () { return class extends undefined {}; });
tryExtends('generator', function () { return class extends function* () {} {}; });
// prototype read exactly once.
var reads = 0;
// A bound function has no own prototype, so a getter can be installed.
var Counted = function () {}.bind(null);
Object.defineProperty(Counted, 'prototype', { get: function () { reads++; return {}; } });
try { class C2 extends Counted {} } catch (e) { p('counted threw', e.name); }
p('reads', reads);
// Default derived constructor forwards every argument.
class Args { constructor() { this.n = arguments.length; this.list = Array.prototype.slice.call(arguments).join('|'); } }
class Fwd extends Args {}
var f = new Fwd(1, 'two', undefined, null);
p(f.n, f.list);
// Default derived constructor does not use Array.prototype[Symbol.iterator].
var savedIter = Array.prototype[Symbol.iterator];
Array.prototype[Symbol.iterator] = function () { throw new Error('iterated'); };
try { new Fwd(1, 2); p('no iteration', new Fwd(3).n); } catch (e) { p('iterated', e.message); }
Array.prototype[Symbol.iterator] = savedIter;
// Extending Error keeps name lookup through the chain.
class MyErr extends Error {}
MyErr.prototype.name = 'MyErr';
var me = new MyErr('m');
p(me.name, me.message, String(me), me instanceof MyErr, me instanceof Error);
class TErr extends TypeError { constructor() { super('t'); this.name = 'TErr'; } }
try { throw new TErr(); } catch (e) { p(e.name, e instanceof TypeError, e instanceof Error, e.message); }
// Extending Function.prototype-less parents: extends null and methods.
class Nul extends null { static s() { return 'static ok'; } m() { return 'm'; } }
p(Nul.s(), Object.getPrototypeOf(Nul.prototype), Object.getPrototypeOf(Nul) === Object.getPrototypeOf(function () {}));
p(Nul.prototype.m.call({}));
// Three-level chain with static inheritance and super in statics.
class L1 { static who() { return 'L1'; } static chain() { return [this.who()]; } }
class L2 extends L1 { static who() { return 'L2'; } static chain() { return super.chain().concat('via2'); } }
class L3 extends L2 { static who() { return 'L3'; } }
p(L3.chain().join(','), L2.chain().join(','));
// A parent swapped after definition: super calls use the [[Prototype]]
// of the class at call time.
class Pa { constructor() { this.from = 'Pa'; } }
class Pb { constructor() { this.from = 'Pb'; } }
class Kid extends Pa { constructor() { super(); } }
Object.setPrototypeOf(Kid, Pb);
p(new Kid().from, new Kid() instanceof Pa);
// super.method looks up the HomeObject's prototype, not this's.
class S1 { who() { return 'S1'; } }
class S2 extends S1 { who() { return 'S2>' + super.who(); } }
class S3 extends S2 { who() { return 'S3>' + super.who(); } }
p(new S3().who());
var borrowed = S2.prototype.who; p(borrowed.call({}));
