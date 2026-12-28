// The delete operator on optional chains, bindings and super references,
// and deletion during for-in (§13.5.1, §14.7.5.9). Kept apart from
// delete.js because FerroJS compiles none of these yet: until it does,
// jsdiff counts this file as skipped.

var log = [];
var target = {};
function getTarget() {
  log.push('object');
  return target;
}

// Optional chains: a short-circuited chain deletes nothing and is true.
var maybe = null;
var present = { q: 1, inner: { z: 1 } };
print('optional null ' + delete maybe?.q);
print('optional present ' + delete present?.q + ' ' + ('q' in present));
print('optional nested ' + delete present.inner?.z + ' ' + ('z' in present.inner));
print('optional deep miss ' + delete present.none?.z);

// Bindings: var, function and parameter bindings are not deletable;
// properties created by assignment to an undeclared name are.
var declared = 1;
function declaredFn() {}
print('delete var ' + delete declared + ' ' + typeof declared);
print('delete function ' + delete declaredFn + ' ' + typeof declaredFn);
implicitGlobal = 3;
print('delete implicit ' + delete implicitGlobal + ' ' + typeof implicitGlobal);
print('delete unresolvable ' + delete neverDeclaredAnywhere);
print('delete global property ' + delete globalThis.declared + ' ' + typeof declared);
globalThis.viaGlobal = 4;
print('delete via globalThis ' + delete viaGlobal + ' ' + typeof viaGlobal);
(function (param) {
  var local = 2;
  print('delete param ' + delete param + ' ' + param + ' local ' + delete local + ' ' + local);
})(7);
(function () {
  let blockScoped = 1;
  const constant = 2;
  print('delete lexical ' + delete blockScoped + ' ' + delete constant + ' ' + blockScoped + constant);
})();
print('delete this ' + delete this);
print('delete literal ' + delete 'str' + ' ' + delete null + ' ' + delete undefined);
print('delete call result ' + delete getTarget());
print('delete expression ' + delete (1 + 2));

print('delete NaN binding ' + delete NaN + ' ' + typeof NaN);

// super references cannot be deleted: the base is evaluated, then
// ReferenceError.
class Parent {
  m() {
    return 1;
  }
}
class ChildClass extends Parent {
  tryDelete() {
    try {
      delete super.m;
      return 'no error';
    } catch (e) {
      return e.name + ' ' + typeof Parent.prototype.m;
    }
  }
  tryComputed() {
    var keyLog = [];
    try {
      delete super[(keyLog.push('key'), 'm')];
    } catch (e) {
      return e.name + ' ' + keyLog.join(',');
    }
    return 'no error';
  }
}
print('super ' + new ChildClass().tryDelete());
print('super computed ' + new ChildClass().tryComputed());

// Enumeration after deletion during for-in: a deleted, not yet visited key
// is skipped.
var iter = { a: 1, b: 2, c: 3 };
var seen = [];
for (var key in iter) {
  seen.push(key);
  if (key === 'a') delete iter.b;
}
print('for-in ' + seen.join(','));

// A deleted Array.prototype method reads as undefined. FerroJS can't say
// so while other Array.prototype methods are unfinished: the guard of task
// 1.13a fails cleanly on any missing name it lists.
(function () {
  var saved = Array.prototype.includes;
  print('builtin method ' + delete Array.prototype.includes + ' ' + typeof [].includes);
  Array.prototype.includes = saved;
})();
