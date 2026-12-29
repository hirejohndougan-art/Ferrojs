// Block scoping: per-iteration `let` bindings in every loop form, TDZ edge
// cases, shadowing, `const`, `switch` and `catch` scopes (side task,
// hold/side-bindings-corpus).

// for (let ...): each iteration gets a fresh copy, and the update
// expression runs in the new copy.
var fl = [];
for (let i = 0; i < 4; i++) fl.push(() => i);
print(fl.map((f) => f()).join());

// Closures made in the loop body see changes made later in that iteration.
var fl2 = [];
for (let i = 0; i < 3; i++) { fl2.push(() => i); i += 10; i -= 10; }
print(fl2.map((f) => f()).join());

// A closure in the test expression captures the iteration it ran in.
var tests = [];
for (let i = 0; tests.push(() => i), i < 2; i++) {}
print(tests.map((f) => f()).join());

// A closure in the update expression captures the next iteration's copy.
var ups = [];
for (let i = 0; i < 3; ups.push(() => i), i++) {}
print(ups.map((f) => f()).join());

// Closures in the initializer see the first copy, not later ones.
var initF;
for (let i = (initF = () => i, 0); i < 3; i++) {}
print(initF());

// Mutating through a closure changes only that iteration's copy.
var setters = [], getters = [];
for (let i = 0; i < 3; i++) { setters.push((v) => { i = v; }); getters.push(() => i); }
setters[1](42);
print(getters.map((f) => f()).join());

// Two bindings in one head are both copied.
var pairs = [];
for (let a = 0, b = 10; a < 3; a++, b--) pairs.push(() => a + ':' + b);
print(pairs.map((f) => f()).join());

// `var` in a for head is one shared binding.
var vf = [];
for (var k = 0; k < 3; k++) vf.push(() => k);
print(vf.map((f) => f()).join());

// const in a C-style for loop: fine when the update doesn't assign it.
var cnt = 0;
for (const c = 5; cnt < 2; cnt++) cnt += c - 5;
print(cnt);
try { for (const c = 0; c < 2; c++) {} } catch (e) { print('const update ' + e.name); }

// Closures in while / do-while bodies with block-scoped bindings.
var wl = [], w = 0;
while (w < 3) { let copy = w; wl.push(() => copy); w++; }
print(wl.map((f) => f()).join());
var dl = [], d = 0;
do { const copy = d * d; dl.push(() => copy); } while (++d < 3);
print(dl.map((f) => f()).join());

// break and continue still leave each iteration's copy intact.
var bc = [];
for (let i = 0; i < 6; i++) { if (i % 2) continue; if (i > 3) break; bc.push(() => i); }
print(bc.map((f) => f()).join());

// TDZ: reading before the declaration, in the initializer itself, and
// through a closure called too early.
try { let t = t + 1; } catch (e) { print('self ' + e.name); }
try { const u = (() => u)(); } catch (e) { print('closure ' + e.name); }
function early() { return late; }
try { early(); } catch (e) { print('early ' + e.name); }
let late = 'now';
print(early());
try { (() => { typeof notYet; let notYet; })(); } catch (e) { print('typeof ' + e.name); }
print(typeof neverDeclared);

// TDZ in a for head.
try { for (let r = r; ;) break; } catch (e) { print('for head ' + e.name); }

// Assigning to const, including compound and update forms.
const K = 1;
try { K = 2; } catch (e) { print('assign ' + e.name); }
try { K += 1; } catch (e) { print('compound ' + e.name); }
try { K++; } catch (e) { print('update ' + e.name); }
try { [K] = [3]; } catch (e) { print('destructure ' + e.name); }
print(K);
// The right side is evaluated before the TypeError.
var sideEffect = 0;
try { K = (sideEffect = 1, 5); } catch (e) { print('rhs first ' + sideEffect); }
// const objects are still mutable.
const box = { n: 1 };
box.n++;
print(box.n);

// Shadowing at several depths; the outer binding is untouched.
let depth = 'outer';
{
  let depth = 'block';
  {
    const depth = 'inner';
    print(depth);
  }
  print(depth);
}
print(depth);
function shadowParam(x) { { let x = 'block'; } return x; }
print(shadowParam('param'));
function shadowVar() { var y = 1; { let y = 2; y++; } return y; }
print(shadowVar());

// switch has one scope for all cases.
function sw(n) {
  switch (n) {
    case 0: { let a = 'zero'; return a; }
    case 1:
      let shared = 'one';
      return shared;
    case 2:
      try { return shared; } catch (e) { return 'tdz ' + e.name; }
    default:
      return 'other';
  }
}
print([sw(0), sw(1), sw(2), sw(9)].join());
var swF = [];
for (let i = 0; i < 3; i++) {
  switch (i) {
    case 1: { let j = i * 100; swF.push(() => j); break; }
    default: swF.push(() => i);
  }
}
print(swF.map((f) => f()).join());

// catch parameters are block-scoped and may be destructured.
var ce = 'outer';
try { throw 'inner'; } catch (ce) { print(ce); ce = 'changed'; }
print(ce);
try { throw { code: 7, info: { why: 'w' } }; } catch ({ code, info: { why } }) { print(code + why); }
try { throw [1, 2]; } catch ([one, two]) { print(one + two); }
try { throw 1; } catch { print('no binding'); }
// Closures in catch capture that catch's binding.
var cc = [];
for (let i = 0; i < 2; i++) { try { throw i; } catch (x) { cc.push(() => x); } }
print(cc.map((f) => f()).join());

// Block-scoped classes and their TDZ.
try { new Later(); } catch (e) { print('class ' + e.name); }
class Later {}
{ class Later { tag() { return 'inner'; } } print(new Later().tag()); }
print(typeof Later);
// Inside a class body its name is a const binding.
class Named { static rename() { try { Named = 1; } catch (e) { return e.name; } } }
print(Named.rename());
print(typeof Named);

// Labeled blocks with block-scoped bindings.
outer: {
  let inLabel = 'before';
  if (inLabel) break outer;
  print('not reached');
}
print('after label');
