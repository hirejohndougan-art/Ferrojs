// Every kind of error the engine itself throws, caught and checked by
// constructor and prototype chain (never by message: messages are
// implementation-defined).
function check(label, f) {
  try {
    print(label + ': no error, ' + f());
  } catch (e) {
    var s = label + ' ' + typeof e + ' ' + e.name;
    s += ' ' + (e instanceof Error) + ' ' + (e instanceof TypeError);
    s += ' ' + (e instanceof ReferenceError) + ' ' + (e instanceof RangeError);
    s += ' ' + (e instanceof SyntaxError);
    print(s);
  }
}

// Calling and constructing.
check('call undefined', function () {
  var u;
  return u();
});
check('call null', function () {
  var n = null;
  return n();
});
check('call number', function () {
  var n = 1;
  return n();
});
check('call string', function () {
  return 'abc'();
});
check('call object', function () {
  return {}();
});
check('call missing method', function () {
  var o = { a: 1 };
  return o.b();
});
check('call missing computed method', function () {
  var o = {};
  var k = 'm' + 1;
  return o[k](1, 2);
});
check('new number', function () {
  var n = 1;
  return new n();
});
check('new object', function () {
  var o = {};
  return new o();
});
check('new undefined', function () {
  var u;
  return new u();
});
check('callee evaluated before args', function () {
  var log = '';
  var u;
  try {
    u((log += 'arg'));
  } catch (e) {
    return log + ' ' + e.name;
  }
});

// Property access on null and undefined.
check('get of undefined', function () {
  var u;
  return u.x;
});
check('get of null', function () {
  var n = null;
  return n.x;
});
check('computed get of null', function () {
  var n = null;
  return n['x' + 1];
});
check('set on undefined', function () {
  var u;
  u.x = 1;
});
check('set on null', function () {
  var n = null;
  n[0] = 1;
});
check('compound set on null', function () {
  var n = null;
  n.x += 1;
});
check('increment property of undefined', function () {
  var u;
  u.x++;
});
check('nested get', function () {
  var o = { a: {} };
  return o.a.b.c;
});
check('string length is fine', function () {
  return 'abc'.length;
});

// Bindings.
check('unresolvable read', function () {
  return notDeclaredAnywhere;
});
check('unresolvable in expression', function () {
  return 1 + alsoNotDeclared;
});
check('typeof unresolvable', function () {
  return typeof stillNotDeclared;
});
check('tdz let read', function () {
  var r = x;
  let x = 1;
  return r;
});
check('tdz let write', function () {
  x = 2;
  let x = 1;
  return x;
});
check('tdz const read', function () {
  var r = c;
  const c = 1;
  return r;
});
check('tdz typeof', function () {
  var r = typeof t;
  let t = 1;
  return r;
});
check('tdz in closure', function () {
  function read() {
    return later;
  }
  var r = read();
  let later = 1;
  return r;
});
check('closure after init', function () {
  function read() {
    return later;
  }
  let later = 'ok';
  return read();
});
check('const assignment', function () {
  const c = 1;
  c = 2;
  return c;
});
check('const compound assignment', function () {
  const c = 1;
  c += 2;
  return c;
});
check('const increment', function () {
  const c = 1;
  c++;
  return c;
});
check('strict unresolvable write', function () {
  'use strict';
  undeclaredStrictTarget = 1;
});

// Operators that throw.
check('instanceof number', function () {
  return {} instanceof 1;
});
check('instanceof object', function () {
  return {} instanceof {};
});
check('in number', function () {
  return 'a' in 1;
});
check('in string', function () {
  return 'length' in 'abc';
});
check('in undefined', function () {
  var u;
  return 'a' in u;
});
check('in object is fine', function () {
  return 'a' in { a: 1 };
});
