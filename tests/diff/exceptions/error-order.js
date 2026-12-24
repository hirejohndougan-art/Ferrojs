// When an operation throws, which of its operands were already evaluated
// (ECMA-262 evaluation order), and what a too-deep recursion throws.
var log = '';
function mark(s, v) {
  log += s;
  return v;
}
function run(label, f) {
  log = '';
  try {
    f();
    print(label + ': no error, log=' + log);
  } catch (e) {
    print(label + ': ' + e.name + ' after [' + log + ']');
  }
}

var u;
var o = {};
const fixed = 1;

// Calls: the callee is checked only after the arguments are evaluated.
run('call undefined', function () {
  u(mark('a', 1), mark('b', 2));
});
run('call missing method', function () {
  o.missing(mark('a', 1), mark('b', 2));
});
run('call missing computed method', function () {
  o[mark('k', 'name')](mark('a', 1));
});
run('new non-constructor', function () {
  var five = 5;
  new five(mark('a', 1));
});
run('call result of call', function () {
  mark('f', function () {})()(mark('a', 1));
});

// Property access on undefined: the key is evaluated first.
run('computed get of undefined', function () {
  u[mark('k', 'x')];
});
run('computed get of null', function () {
  var n = null;
  n[mark('k', 'x')];
});
run('get through a missing object', function () {
  mark('a', o).inner.deeper;
});

// Assignments: the right-hand side runs before the store fails.
run('set on undefined', function () {
  u.x = mark('v', 1);
});
run('computed set on undefined', function () {
  u[mark('k', 'x')] = mark('v', 1);
});
run('const assignment', function () {
  fixed = mark('v', 2);
});
run('strict unresolvable assignment', function () {
  'use strict';
  undeclaredOrderTarget = mark('v', 1);
});
run('compound set on undefined', function () {
  u.x += mark('v', 1);
});

// Binary operators: the left side runs first; an unresolvable reference
// throws when it is read.
run('unresolvable on the left', function () {
  undeclaredOrderLeft + mark('r', 1);
});
run('unresolvable on the right', function () {
  mark('l', 1) + undeclaredOrderRight;
});
run('instanceof', function () {
  mark('l', {}) instanceof mark('r', {});
});
run('in', function () {
  mark('l', 'k') in mark('r', 3);
});
run('short-circuit skips the throw', function () {
  false && undeclaredShortCircuit;
  true || u.x;
  mark('done', 0);
});
run('conditional skips the throw', function () {
  true ? mark('yes', 1) : u.x;
});
run('comma', function () {
  mark('a', 1), u.x, mark('never', 2);
});

// Arguments are evaluated left to right; the first throw stops the rest.
function three(a, b, c) {
  return a + b + c;
}
run('argument throws', function () {
  three(mark('a', 1), u.x, mark('c', 3));
});
run('object literal value throws', function () {
  var made = { a: mark('a', 1), b: u.x, c: mark('c', 3) };
  return made;
});

// Too much recursion is a RangeError that can be caught, and the engine
// keeps working afterwards.
function down(n) {
  return down(n + 1) + 1;
}
function overflow() {
  try {
    down(0);
    return 'no overflow';
  } catch (e) {
    return e.name + ' ' + (e instanceof RangeError) + ' ' + (e instanceof Error);
  }
}
print(overflow());
print(overflow());
function sum(n) {
  return n === 0 ? 0 : n + sum(n - 1);
}
print(sum(500));
function overflowWithFinally() {
  var fin = 0;
  function deep(n) {
    try {
      return deep(n + 1);
    } finally {
      fin++;
    }
  }
  try {
    deep(0);
  } catch (e) {
    return e.name + ' finally ran: ' + (fin > 0);
  }
}
print(overflowWithFinally());
