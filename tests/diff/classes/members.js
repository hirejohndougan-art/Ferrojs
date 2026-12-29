// Property attributes of class members, the prototype and constructor
// links, member order, and static name/length overrides.
function p() { var s = []; for (var i = 0; i < arguments.length; i++) s.push(String(arguments[i])); print(s.join(' ')); }
function d(o, k) {
  var x = Object.getOwnPropertyDescriptor(o, k);
  if (x === undefined) return k + ':none';
  var s = k + ':';
  if ('value' in x) s += 'v' + (x.writable ? 'W' : '-');
  else s += (x.get ? 'g' : '-') + (x.set ? 's' : '-');
  return s + (x.enumerable ? 'E' : '-') + (x.configurable ? 'C' : '-');
}
class A {
  constructor() { this.own = 1; }
  m() {}
  get g() { return 1; }
  set g(v) {}
  get onlyGet() { return 2; }
  static sm() {}
  static get sg() { return 3; }
  f = 4;
  static sf = 5;
}
p([d(A.prototype, 'm'), d(A.prototype, 'g'), d(A.prototype, 'onlyGet'),
  d(A.prototype, 'constructor'), d(A, 'prototype'), d(A, 'sm'), d(A, 'sg'),
  d(A, 'sf'), d(A, 'name'), d(A, 'length')].join(' '));
var a = new A();
p([d(a, 'own'), d(a, 'f'), d(a, 'm')].join(' '));
p(Object.getOwnPropertyNames(A.prototype).join(','));
p(Object.getOwnPropertyNames(A).join(','));
p(Object.keys(a).join(','), JSON.stringify(a));
p(A.prototype.constructor === A, Object.getPrototypeOf(a) === A.prototype);
p(Object.getPrototypeOf(A) === Object.getPrototypeOf(function () {}));
p(Object.getPrototypeOf(A.prototype) === Object.prototype);
// Methods have no prototype and cannot be constructed.
p('prototype' in A.prototype.m, typeof A.prototype.m, A.prototype.m.name);
try { new a.m(); p('constructed'); } catch (e) { p('new method', e.name); }
var gd = Object.getOwnPropertyDescriptor(A.prototype, 'g');
p(gd.get.name, gd.set.name, 'prototype' in gd.get);
try { new gd.get(); } catch (e) { p('new getter', e.name); }
// Assigning to a getter-only accessor in strict class code throws.
class RO { get v() { return 1; } put() { this.v = 2; } }
try { new RO().put(); p('no throw'); } catch (e) { p('getter-only', e.name); }
// Assigning to a method replaces it on the instance, not the prototype.
var a2 = new A(); a2.m = 7; p(a2.m, typeof A.prototype.m);
// Static name and length can be redefined by the class itself.
class N1 { static name = 'renamed'; }
class N2 { static name() { return 'fn'; } }
class N3 { static length = 42; constructor(a, b) {} }
class N4 { constructor(a, b = 1, c) {} }
p(N1.name, typeof N2.name, N2.name(), N3.length, N4.length);
// The prototype property cannot be reassigned.
class P1 {}
var oldProto = P1.prototype;
P1.prototype = {}; p(P1.prototype === oldProto);
try { (function () { 'use strict'; P1.prototype = {}; })(); } catch (e) { p('strict proto', e.name); }
// Class bodies are strict: undeclared assignment throws.
class Strict { static run() { try { undeclaredInClass = 1; return 'sloppy'; } catch (e) { return e.name; } } }
p(Strict.run());
class Strict2 { static t() { return this; } }
var t = Strict2.t; p(t());
// Accessor pair defined in two halves keeps both.
class Pair { get x() { return this._x; } m() {} set x(v) { this._x = v * 2; } }
var pr = new Pair(); pr.x = 5; p(pr.x, d(Pair.prototype, 'x'));
// A later data method replaces an accessor and vice versa.
class Rep { get k() { return 'get'; } k() { return 'method'; } }
class Rep2 { k() { return 'method'; } get k() { return 'get'; } }
p(typeof Rep.prototype.k, new Rep2().k, d(Rep2.prototype, 'k'));
// Numeric and string-literal member names.
class Lit { 1() { return 'one'; } 'two words'() { return 2; } static 0x10 = 'hex'; 1.5e1 = 'f'; }
p(new Lit()[1](), new Lit()['two words'](), Lit[16], new Lit()[15]);
p(Object.getOwnPropertyNames(Lit.prototype).join(','));
