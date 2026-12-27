// Arrow functions in class field initializers (their `this` is the
// instance) and super property access and super() calls inside arrows:
// in fields, nested in methods, in static fields and in derived
// constructors. Listed in pending.txt until the compiler supports them.
function p() { var s = []; for (var i = 0; i < arguments.length; i++) s.push(String(arguments[i])); print(s.join(' ')); }
class Base { constructor(x) { this.x = x; } hi() { return 'base hi'; } static shi() { return 'static hi'; } }
class Arrows extends Base {
  tag = 'T';
  viaSuper = () => super.hi();
  later() { return () => () => this.tag + super.hi(); }
  static viaStatic = () => super.shi();
}
class Fields { tag = 'F'; getTag = () => this.tag; static who = 'S'; static getWho = () => this.who; }
var fl = new Fields(); var gt = fl.getTag;
p(gt(), gt.call({ tag: 'x' }), Fields.getWho(), fl.hasOwnProperty('getTag'), Fields.prototype.hasOwnProperty('getTag'));
var ar = new Arrows(1);
p(ar.viaSuper(), ar.later()()(), Arrows.viaStatic());
// The arrow keeps its home object even when called on another receiver.
var v = ar.viaSuper; p(v.call({}));
// super() inside an arrow in a derived constructor binds this once.
class ArrowSuper extends Base {
  constructor() { var go = () => super('via arrow'); go(); this.done = true; }
}
var as = new ArrowSuper(); p(as.done, as.x, as.hi());
class Twice extends Base {
  constructor() { var go = () => super(1); go(); try { go(); } catch (e) { p('second', e.name); } }
}
new Twice();
// super property assignment through an arrow sets on this.
class Setter extends Base { put() { var f = () => { super.y = 5; }; f(); return this.y; } }
p(new Setter(0).put());
