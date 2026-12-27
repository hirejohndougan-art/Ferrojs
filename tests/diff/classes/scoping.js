// Class bindings: block scoping, the temporal dead zone, the inner name
// binding of class expressions, and instances that outlive their scope.
function p() { var s = []; for (var i = 0; i < arguments.length; i++) s.push(String(arguments[i])); print(s.join(' ')); }
// Declarations are block scoped and not hoisted like functions.
try { new Early(); } catch (e) { p('before decl', e.name); }
class Early {}
p(typeof Early);
{ class Inner { who() { return 'block'; } } p(new Inner().who()); }
p(typeof Inner);
// A block-local class shadows an outer one.
class Sh { who() { return 'outer'; } }
{ class Sh { who() { return 'inner'; } } p(new Sh().who()); }
p(new Sh().who());
// typeof in the TDZ throws, unlike an undeclared name.
{ try { typeof Tdz; } catch (e) { p('typeof tdz', e.name); } class Tdz {} }
p(typeof NeverDeclared);
// A function declared before the class but called after sees it.
function makeLater() { return new Later().v; }
class Later { constructor() { this.v = 'later'; } }
p(makeLater());
// Class expression names are visible only inside the class.
var Expr = class Hidden { static self() { return Hidden; } who() { return typeof Hidden; } };
p(Expr.self() === Expr, new Expr().who(), typeof Hidden);
// Assigning to the inner name throws even in a method.
var Expr2 = class Fixed { static change() { try { Fixed = 0; return 'changed'; } catch (e) { return e.name; } } };
p(Expr2.change(), typeof Expr2);
// The outer binding of a declaration is mutable; methods keep the inner one.
class Mut { static me() { return Mut; } }
var orig = Mut; Mut = 'replaced';
p(orig.me() === orig, Mut);
// Classes in switch cases share the switch block.
function sw(k) {
  switch (k) {
    case 1: class S1 { v() { return 'one'; } } return new S1().v();
    case 2: try { return new S1().v(); } catch (e) { return 'case2 ' + e.name; }
  }
}
p(sw(1), sw(2));
// Instances keep their class and closure after the defining scope ends.
function make(n) { var hidden = n * 2; class K { get h() { return hidden; } bump() { return ++hidden; } } return new K(); }
var k1 = make(1), k2 = make(10);
k1.bump(); k1.bump();
p(k1.h, k2.h, Object.getPrototypeOf(k1) === Object.getPrototypeOf(k2));
// A heritage expression that refers to the class itself is in its TDZ.
try { class Loop extends Loop {} } catch (e) { p('self heritage', e.name); }
// Computed keys run with the class binding in its TDZ.
try { class Ck { [Ck.name]() {} } } catch (e) { p('computed tdz', e.name); }
// Static initializers see the binding initialized.
class Ready { static selfName = Ready.name; static count = Ready.selfName.length; }
p(Ready.selfName, Ready.count);
