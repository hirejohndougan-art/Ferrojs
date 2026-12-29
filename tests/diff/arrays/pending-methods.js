// Array.prototype methods not built yet (Phase 2): copyWithin, flat,
// flatMap and the ES2023 copies toReversed, toSorted, toSpliced, with.
function p(x) {
  print(String(x));
}
function show(a) {
  var parts = [];
  for (var i = 0; i < a.length; i++) parts.push(i in a ? String(a[i]) : '_');
  return a.length + ':[' + parts.join(',') + ']';
}
function own(o) {
  var keys = Object.keys(o);
  var parts = [];
  for (var i = 0; i < keys.length; i++) parts.push(keys[i] + '=' + String(o[keys[i]]));
  return '{' + parts.join(',') + '}';
}
var AP = Array.prototype;
var h = [1, , 3, , 5];

// Holes.
var cw = [1, , 3, , 5];
p('copyWithin ' + show(cw.copyWithin(0, 1)));
p('flat ' + show([1, , [2, , 3]].flat()));
p('flatMap ' + show([1, , 3].flatMap(function (x) {
  return [x, , x];
})));
// Methods that fill holes with undefined.
p('toReversed ' + show(h.toReversed()));
p('toSorted ' + show([3, , 1].toSorted()));
p('toSpliced ' + show(h.toSpliced(0, 1)));
p('with ' + show(h.with(0, 'w')));

// Generic receivers.
var cw = { 0: 'a', 1: 'b', 2: 'c', length: 3 };
AP.copyWithin.call(cw, 1, 0);
p('copyWithin ' + own(cw));

// flat and flatMap.
var deep = [1, [2, [3, [4, [5]]]]];
p(deep.flat().length + ' ' + deep.flat(2).length + ' ' + deep.flat(Infinity).join() + ' ' + deep.flat(0).length);
p(deep.flat(-1).length + ' ' + deep.flat('2').length + ' ' + deep.flat(undefined).length);
p([[1, 2], [3]].flatMap(function (x) {
  return x;
}).join() + ' ' + [1, 2].flatMap(function (x) {
  return [[x]];
}).length);
p([1, 2].flatMap(function (x, i, arr) {
  return this.k + x + i + arr.length;
}, { k: 'k' }).join());
try {
  [1].flatMap();
} catch (e) {
  p('flatMap ' + e.name);
}
p([{ length: 1, 0: 'not flattened' }].flat().length);

// ES2023 copies.
var orig = [3, 1, 2];
var sorted = orig.toSorted();
p(sorted.join() + ' ' + orig.join() + ' ' + (sorted !== orig));
p(orig.toSorted(function (x, y) {
  return y - x;
}).join());
p(orig.toReversed().join() + ' ' + orig.join());
p(orig.toSpliced(1, 1, 'a', 'b').join() + ' ' + orig.join());
p(orig.toSpliced().join() + ' ' + orig.toSpliced(1).join() + ' ' + orig.toSpliced(-1, 0, 'end').join());
p(orig.with(0, 'w').join() + ' ' + orig.with(-1, 'last').join() + ' ' + orig.join());
var bads = [3, -4, 1.5e10];
for (var k = 0; k < bads.length; k++) {
  try {
    orig.with(bads[k], 0);
  } catch (e) {
    p('with ' + bads[k] + ' ' + e.name);
  }
}
p(orig.with(1.9, 'trunc').join());
try {
  orig.toSorted('nope');
} catch (e) {
  p('toSorted ' + e.name);
}
p(Array.prototype.toReversed.call({ length: 2, 0: 'a', 1: 'b' }).join());

p([1, 2, 3, 4, 5].copyWithin(-2).join() + ' ' + [1, 2, 3, 4, 5].copyWithin(0, 3, 4).join() + ' ' + [1, 2, 3, 4, 5].copyWithin(1, -2, -1).join() + ' ' + [1, 2, 3, 4, 5].copyWithin(2, 0).join());
