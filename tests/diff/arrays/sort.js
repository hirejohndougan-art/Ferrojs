// Array.prototype.sort: stability, the default string order, comparator
// results that aren't -1/0/1, undefined and holes last, and errors.
function p(x) {
  print(String(x));
}

p([10, 9, 1, 100, 25].sort().join());
p(['b', 'B', 'a', 'A', '_', '1', ''].sort().join('|'));
p([true, false, null, 'null', 'true'].sort().join());
p(['\uD83D\uDE00', '\uFF5E', 'z'].sort().map(function (s) {
  return s.charCodeAt(0).toString(16);
}).join());
p([-1, -0, 0, 1, -2].sort().join() + ' ' + [-1, -0, 0, 1, -2].sort(function (a, b) {
  return a - b;
}).map(function (x) {
  return Object.is(x, -0) ? '-0' : String(x);
}).join());

// Stable: equal keys keep their order.
var people = [];
var names = 'abcdefghijklmnopqrstuvwxyz';
for (var i = 0; i < 26; i++) people.push({ n: names[i], k: i % 3 });
people.sort(function (x, y) {
  return x.k - y.k;
});
p(people.map(function (o) {
  return o.n;
}).join(''));

// Comparator results: any number, converted with ToNumber; NaN is 0.
p([3, 1, 2].sort(function (a, b) {
  return (a - b) * 1000.5;
}).join());
p([3, 1, 2].sort(function (a, b) {
  return String(a - b);
}).join());
p([3, 1, 2].sort(function () {
  return NaN;
}).join());
p([3, 1, 2].sort(function (a, b) {
  return a < b;
}).length);

// undefined sorts last and is never passed to the comparator.
var passed = [];
var withU = [3, undefined, 1, undefined, 2];
withU.sort(function (a, b) {
  passed.push(a === undefined || b === undefined);
  return a - b;
});
p(withU.join() + ' ' + passed.indexOf(true));

// Holes go after undefined; the count is kept.
var mixed = [, 'b', undefined, , 'a'];
mixed.sort();
var shape = [];
for (var j = 0; j < mixed.length; j++) shape.push(j in mixed ? String(mixed[j]) : '_');
p(shape.join());

// The comparator must be undefined or callable, checked first.
var badCmps = [null, 1, 'x', {}];
var out = [];
for (var k = 0; k < badCmps.length; k++) {
  try {
    [2, 1].sort(badCmps[k]);
    out.push('ok');
  } catch (e) {
    out.push(e.name);
  }
}
p(out.join());
try {
  [].sort(null);
} catch (e) {
  p('empty ' + e.name);
}

// An exception in the comparator stops the sort.
var arr = [5, 4, 3, 2, 1];
try {
  arr.sort(function () {
    throw new RangeError('stop');
  });
} catch (e) {
  p(e.name + ' ' + arr.length);
}

// toString of the elements is called in default sort.
var calls = 0;
var obj = {
  toString: function () {
    calls++;
    return 'm';
  },
};
[obj, 'z', 'a'].sort();
p(calls > 0);

// Sorting returns the same array; sorting a large array.
var big = [];
for (var n = 0; n < 2000; n++) big.push((n * 7919) % 2003);
var res = big.sort(function (a, b) {
  return a - b;
});
var ok = res === big;
for (var m = 1; m < big.length; m++) if (big[m - 1] > big[m]) ok = false;
p(ok + ' ' + big[0] + ' ' + big[big.length - 1]);

// Comparator that changes the array: the result is a permutation of the
// original values (implementation-defined order, so only check counts).
var victim = [3, 2, 1];
victim.sort(function (a, b) {
  victim.length = 3;
  return a - b;
});
p(victim.length);
