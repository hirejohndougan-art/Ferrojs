// Generator states (ECMAScript 27.5.3): suspended-start, suspended-yield,
// executing and completed, and what next/return/throw do in each.
// tests/diff/functions/generator-protocol.js covers the common paths; this
// file covers the edges.

// return() and throw() before the first next(): the body never runs, so its
// finally block doesn't either, and the generator is completed afterwards.
function* withCleanup() {
  try {
    print('body started');
    yield 1;
  } finally {
    print('cleanup ran');
  }
}
let g = withCleanup();
let r = g.return('early');
print('return before start: ' + r.value + ' ' + r.done);
r = g.next();
print('then next: ' + r.value + ' ' + r.done);

g = withCleanup();
try {
  g.throw(new RangeError('before start'));
} catch (e) {
  print('throw before start rethrown: ' + e.name);
}
r = g.next();
print('then next: ' + r.value + ' ' + r.done);

// A completed generator: next gives {undefined, true}, return echoes its
// argument, throw rethrows its argument.
function* once() {
  yield 'only';
  return 'finished';
}
g = once();
print([g.next().value, g.next().value, g.next().value].join(','));
r = g.return(7);
print('return after completion: ' + r.value + ' ' + r.done);
try {
  g.throw('thrown after completion');
} catch (e) {
  print('caught ' + e);
}

// The value passed to the first next() is dropped.
function* firstArg() {
  const a = yield 'started';
  const b = yield 'got ' + a;
  return 'got ' + b;
}
g = firstArg();
print([g.next('lost').value, g.next('x').value, g.next('y').value].join(' / '));

// Calling next() on a generator from inside its own body is a TypeError,
// and the generator keeps running normally afterwards.
let self;
function* reentrant() {
  try {
    self.next();
  } catch (e) {
    print('reentrant next: ' + e.name);
  }
  try {
    self.return();
  } catch (e) {
    print('reentrant return: ' + e.name);
  }
  try {
    self.throw(1);
  } catch (e) {
    print('reentrant throw: ' + e.name);
  }
  yield 'still alive';
}
self = reentrant();
print(self.next().value);
print(self.next().done);

// An exception escaping the body completes the generator.
function* fails() {
  yield 1;
  throw new TypeError('inside');
}
g = fails();
g.next();
try {
  g.next();
} catch (e) {
  print('escaped: ' + e.name);
}
r = g.next();
print('after escape: ' + r.value + ' ' + r.done);

// return() while suspended inside try/finally: the finally block can yield,
// and the pending return resumes once it is done. A return inside finally
// overrides the pending one.
function* yieldsInFinally() {
  try {
    yield 'in try';
  } finally {
    yield 'in finally 1';
    yield 'in finally 2';
  }
  yield 'never';
}
g = yieldsInFinally();
const steps = [];
steps.push(g.next().value);
r = g.return('requested');
steps.push(r.value + ':' + r.done);
r = g.next();
steps.push(r.value + ':' + r.done);
r = g.next();
steps.push(r.value + ':' + r.done);
r = g.next();
steps.push(r.value + ':' + r.done);
print(steps.join(' | '));

function* overrides() {
  try {
    yield 1;
  } finally {
    return 'from finally';
  }
}
g = overrides();
g.next();
r = g.return('requested');
print('override: ' + r.value + ' ' + r.done);

// throw() caught by the body, which then keeps yielding.
function* resilient() {
  let n = 0;
  while (n < 3) {
    try {
      yield n;
    } catch (e) {
      print('resilient caught ' + e);
    }
    n++;
  }
}
g = resilient();
const seen = [g.next().value, g.throw('a').value, g.throw('b').value];
r = g.throw('c');
print(seen.join(',') + ' then ' + r.value + ' ' + r.done);

// A catch in finally-less try sees throw() but return() goes straight past.
function* catchOnly() {
  try {
    yield 'x';
  } catch (e) {
    print('catchOnly should not see return');
  }
  print('after try: should not run');
}
g = catchOnly();
g.next();
r = g.return('skip');
print('catchOnly return: ' + r.value + ' ' + r.done);
