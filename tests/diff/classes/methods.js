// Generator, async, symbol-keyed and arrow-capturing members, and
// classes created in loops and closures.
function p() { var s = []; for (var i = 0; i < arguments.length; i++) s.push(String(arguments[i])); print(s.join(' ')); }
class Bag {
  constructor() { this.items = ['a', 'b', 'c']; }
  *[Symbol.iterator]() { for (var i = 0; i < this.items.length; i++) yield this.items[i]; }
  *pairs() { var it = this[Symbol.iterator](), i = 0, r; while (!(r = it.next()).done) yield i++ + '=' + r.value; }
  static *range(n) { for (var i = 0; i < n; i++) yield i; }
  get [Symbol.toStringTag]() { return 'Bag'; }
}
var bag = new Bag();
p([...bag].join(','), [...bag.pairs()].join(' '), [...Bag.range(4)].join(''));
p(Object.prototype.toString.call(bag));
p(typeof Bag.prototype.pairs, 'prototype' in Bag.prototype.pairs);
var desc = Object.getOwnPropertyDescriptor(Bag.prototype, Symbol.iterator);
p(desc.enumerable, desc.writable, desc.value.name);
// Arrow functions in methods capture this (arrows in field initializers
// and super in arrows are in pending-arrows.js).
class Arrows {
  constructor() { this.tag = 'T'; this.getTag = () => this.tag; }
  later() { return () => () => this.tag + '!'; }
}
var ar = new Arrows();
var g = ar.getTag;
p(g(), ar.later()()(), g.call({ tag: 'other' }));
// Async methods.
class Svc {
  async load(x) { return 'loaded ' + x; }
  static async twice(x) { var a = await new Svc().load(x); return a + ' twice'; }
}
p(Svc.prototype.load.name, typeof Svc.prototype.load);
Svc.twice('q').then(function (v) { p(v); });
// Classes defined in a loop are distinct, each closing over its binding.
var made = [];
for (let i = 0; i < 3; i++) made.push(class { v() { return i; } });
p(made.map(function (C) { return new C().v(); }).join(','), made[0] === made[1]);
function factory(tag) { return class { static t = tag; who() { return tag; } }; }
var F1 = factory('one'), F2 = factory('two');
p(F1.t, new F2().who(), new F1() instanceof F2);
// Methods are shared, fields are per instance.
class Share { m() {} f = function () {}; }
var s1 = new Share(), s2 = new Share();
p(s1.m === s2.m, s1.f === s2.f);
// Instance fields see earlier fields and the constructor's arguments
// only through this.
class Order { a = 1; b = this.a + 1; c = this.b * 10; }
var o = new Order(); p(o.a, o.b, o.c);
// Getters and setters with inheritance and override of one half.
class G1 { get v() { return 'g1'; } set v(x) { this.set1 = x; } }
class G2 extends G1 { get v() { return 'g2+' + super.v; } }
var g2 = new G2(); g2.v = 9;
p(g2.v, g2.set1, Object.getOwnPropertyDescriptor(G2.prototype, 'v').set);
// Method chaining that returns this.
class Chain { constructor() { this.s = ''; } add(x) { this.s += x; return this; } }
p(new Chain().add('a').add('b').add('c').s);
// Recursion through the class name and through this.constructor.
class Fact { static of(n) { return n <= 1 ? 1 : n * Fact.of(n - 1); } again(n) { return this.constructor.of(n); } }
p(Fact.of(10), new Fact().again(5));
