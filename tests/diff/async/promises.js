// Promise jobs (task 1.14): the order reactions, thenables and `finally`
// run in, and how rejections travel down a chain. Function expressions
// only, so the file runs before arrow-free async features exist.
var log = '';
function note(s) {
  log += s + ' ';
}

var p = new Promise(function (resolve) {
  note('executor');
  resolve(1);
});
p.then(function (v) {
  note('a' + v);
  return v + 1;
}).then(function (v) {
  note('b' + v);
  throw new RangeError('boom');
}).then(function () {
  note('skipped');
}).catch(function (e) {
  note('caught ' + e.name);
  return 'recovered';
}).finally(function () {
  note('finally');
}).then(function (v) {
  note('after finally ' + v);
});

// A thenable takes an extra job before it settles the promise.
var thenable = {
  then: function (resolve) {
    note('thenable.then');
    resolve('T');
  }
};
Promise.resolve(thenable).then(function (v) {
  note('thenable ' + v);
});
Promise.resolve().then(function () {
  note('t1');
}).then(function () {
  note('t2');
}).then(function () {
  note('t3');
});

// Returning a promise from a handler costs two more jobs.
Promise.resolve().then(function () {
  note('r0');
  return Promise.resolve('inner');
}).then(function (v) {
  note('r ' + v);
});

// Settling twice does nothing; a throw after resolving is ignored.
new Promise(function (resolve, reject) {
  resolve('first');
  resolve('second');
  reject('third');
  throw new Error('ignored');
}).then(function (v) {
  note('once ' + v);
});

// A promise can't resolve to itself.
var selfResolve;
var self = new Promise(function (r) {
  selfResolve = r;
});
selfResolve(self);
self.catch(function (e) {
  note('self ' + e.name);
});

// A `then` getter that throws rejects the promise.
var poisoned = {
  get then() {
    throw new SyntaxError('poison');
  }
};
Promise.resolve(poisoned).catch(function (e) {
  note('poisoned ' + e.name);
});

// Rejections pass through handlers that don't handle them.
Promise.reject('no').then(function () {
  note('not called');
}).finally(function () {
  note('finally on rejection');
}).then(null, function (r) {
  note('reason ' + r);
});

var wr = Promise.withResolvers();
wr.promise.then(function (v) {
  note('withResolvers ' + v);
});
wr.resolve('yes');

try {
  Promise(function () {});
} catch (e) {
  note('call ' + e.name);
}
note('sync end');

Promise.resolve().then(function () {
  // Queued last: runs after every job above that was queued earlier.
  var tail = Promise.resolve();
  for (var i = 0; i < 12; i = i + 1) {
    tail = tail.then(function () {});
  }
  tail.then(function () {
    print(log);
  });
});
