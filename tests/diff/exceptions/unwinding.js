// How throw, return, break and continue travel through try, catch and
// finally (ECMA-262 §14.15), within one function and across frames.
var log = '';
function note(s) {
  log += s + ' ';
}
function flush(label) {
  print(label + ': ' + log);
  log = '';
}

// Through several frames, each with a finally.
function level3() {
  try {
    note('l3');
    throw new RangeError('deep');
  } finally {
    note('f3');
  }
}
function level2() {
  try {
    level3();
    note('unreachable2');
  } finally {
    note('f2');
  }
}
function level1() {
  try {
    level2();
  } catch (e) {
    note('caught ' + e.name + ' ' + e.message);
  } finally {
    note('f1');
  }
  return 'done';
}
note(level1());
flush('frames');

// A catch in the middle stops the unwinding; the outer catch never runs.
function middle() {
  try {
    level3();
  } catch (e) {
    note('middle caught');
    return 'recovered';
  }
}
try {
  note(middle());
} catch (e) {
  note('outer should not run');
}
flush('middle');

// Rethrowing and throwing a new error from catch.
function rethrow() {
  try {
    throw new TypeError('first');
  } catch (e) {
    note('saw ' + e.message);
    throw e;
  } finally {
    note('finally after rethrow');
  }
}
try {
  rethrow();
} catch (e) {
  note('got ' + e.message + ' ' + e.name);
}
function replace() {
  try {
    throw new TypeError('first');
  } catch (e) {
    throw new ReferenceError('second');
  }
}
try {
  replace();
} catch (e) {
  note('got ' + e.message + ' ' + e.name);
}
flush('rethrow');

// finally overrides: return beats throw, throw beats return, the later
// return wins, and a finally without its own completion keeps the earlier.
function returnBeatsThrow() {
  try {
    throw new Error('lost');
  } finally {
    return 'finally return';
  }
}
function throwBeatsReturn() {
  try {
    return 'lost';
  } finally {
    throw new SyntaxError('from finally');
  }
}
function laterReturn() {
  try {
    return 'try';
  } finally {
    return 'finally';
  }
}
function keepsReturn() {
  var x = 'before';
  try {
    return x;
  } finally {
    x = 'changed in finally';
  }
}
function throwReplacesThrow() {
  try {
    throw new TypeError('first');
  } finally {
    throw new RangeError('second');
  }
}
note(returnBeatsThrow());
try {
  throwBeatsReturn();
} catch (e) {
  note(e.name);
}
note(laterReturn());
note(keepsReturn());
try {
  throwReplacesThrow();
} catch (e) {
  note(e.name + ':' + e.message);
}
flush('override');

// break and continue leave through finally blocks.
for (var i = 0; i < 4; i++) {
  try {
    if (i === 1) continue;
    if (i === 3) break;
    note('body' + i);
  } finally {
    note('fin' + i);
  }
}
flush('loop');

var n = 0;
while (true) {
  try {
    try {
      n++;
      if (n > 2) break;
    } finally {
      note('inner' + n);
    }
  } finally {
    note('outer' + n);
  }
}
flush('nested break');

outer: for (var a = 0; a < 3; a++) {
  for (var b = 0; b < 3; b++) {
    try {
      if (b === 1) continue outer;
      if (a === 2) break outer;
      note(a + '' + b);
    } finally {
      note('f' + a + b);
    }
  }
}
flush('labels');

// A finally that breaks out of its loop cancels a throw and a return.
function cancelThrow() {
  for (var k = 0; k < 1; k++) {
    try {
      throw new Error('cancelled');
    } finally {
      break;
    }
  }
  return 'throw cancelled';
}
function cancelReturn() {
  do {
    try {
      return 'never';
    } finally {
      continue;
    }
  } while (false);
  return 'return cancelled';
}
note(cancelThrow());
note(cancelReturn());
flush('cancel');

// switch inside try, try inside switch.
function sw(v) {
  try {
    switch (v) {
      case 1:
        throw new TypeError('one');
      case 2:
        return 'two';
      default:
        note('default');
    }
  } catch (e) {
    return 'caught ' + e.message;
  } finally {
    note('sw' + v);
  }
  return 'fell out';
}
note(sw(1));
note(sw(2));
note(sw(3));
function sw2(v) {
  switch (v) {
    case 'a':
      try {
        break;
      } finally {
        note('case a finally');
      }
    case 'b':
      note('not reached from a');
  }
  return 'after switch';
}
note(sw2('a'));
flush('switch');

// Thrown values of every type.
function throwIt(v) {
  try {
    throw v;
  } catch (e) {
    return typeof e + ':' + (e === v || (e !== e && v !== v));
  }
}
note(throwIt(undefined));
note(throwIt(null));
note(throwIt(0));
note(throwIt(NaN));
note(throwIt('str'));
note(throwIt(true));
note(throwIt({ k: 1 }));
note(throwIt(function () {}));
flush('values');

// Errors thrown inside callbacks and closures reach the caller's catch.
function callWith(f) {
  try {
    return f();
  } finally {
    note('callWith finally');
  }
}
try {
  callWith(function () {
    var u;
    return u.x;
  });
} catch (e) {
  note('callback ' + e.name);
}
function counter() {
  var count = 0;
  return function () {
    count++;
    if (count === 3) throw new RangeError('three');
    return count;
  };
}
var next = counter();
try {
  note(next());
  note(next());
  note(next());
} catch (e) {
  note(e.message);
}
note(next());
flush('closures');

// The catch parameter is scoped to the catch block.
var shadow = 'outer';
try {
  throw 'inner';
} catch (shadow) {
  note(shadow);
  shadow = 'assigned';
  note(shadow);
}
note(shadow);
try {
  throw 1;
} catch {
  note('no binding');
}
flush('catch scope');

// A loop that throws and catches many times keeps working.
var caught = 0;
for (var r = 0; r < 1000; r++) {
  try {
    if (r % 3 === 0) throw new Error('x' + r);
    if (r % 3 === 1) null.x;
  } catch (e) {
    caught++;
  } finally {
    if (r === 999) note('last finally');
  }
}
note(caught);
flush('many');
