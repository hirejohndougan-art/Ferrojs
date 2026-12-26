// Holes in arrays: which methods visit them, which keep them and which
// turn them into undefined.
function p(x) {
  print(String(x));
}
function show(a) {
  var parts = [];
  for (var i = 0; i < a.length; i++) parts.push(i in a ? String(a[i]) : '_');
  return a.length + ':[' + parts.join(',') + ']';
}

var h = [1, , 3, , 5];
p(show(h) + ' ' + (1 in h) + ' ' + h.hasOwnProperty(3));
p(show([, ]) + ' ' + show([, , ]) + ' ' + show([1, ]) + ' ' + show([, 1]));

var seen = [];
h.forEach(function (v, i) {
  seen.push(i);
});
p('forEach ' + seen.join());
p('map ' + show(h.map(function (v) {
  return v * 2;
})));
p('filter ' + show(h.filter(function () {
  return true;
})));
var cnt = 0;
p('some ' + h.some(function () {
  cnt++;
  return false;
}) + ' ' + cnt);
cnt = 0;
p('every ' + h.every(function () {
  cnt++;
  return true;
}) + ' ' + cnt);
p('reduce ' + h.reduce(function (acc, v, i) {
  return acc + '|' + i;
}, 's'));
p('reduceRight ' + h.reduceRight(function (acc, v, i) {
  return acc + '|' + i;
}, 's'));
var fi = [];
h.find(function (v, i) {
  fi.push(i + '=' + v);
});
p('find visits holes ' + fi.join());
p('findIndex ' + h.findIndex(function (v) {
  return v === undefined;
}) + ' findLast ' + h.findLast(function (v) {
  return v === undefined;
}) + ' findLastIndex ' + h.findLastIndex(function (v) {
  return v === undefined;
}));
p('indexOf ' + h.indexOf(undefined) + ' includes ' + h.includes(undefined));
p('join ' + h.join('-') + ' toString ' + h.toString());

// Methods that keep holes.
p('slice ' + show(h.slice(0, 4)));
p('concat ' + show(h.concat([6, , 8])));
p('reverse ' + show([1, , 3, , ].reverse()));
var sp = [1, , 3, , 5];
p('splice ' + show(sp.splice(1, 2)) + ' left ' + show(sp));

p('fill ' + show(Array(3).fill(7)));
p('keys ' + Array.prototype.concat.call([], [...[, 'a'].keys()]).join());
p('values ' + show([...[, 'a'].values()]));
p('spread ' + show([...h]));

// sort moves holes to the end, after undefined.
var so = [3, undefined, , 1, , undefined, 2];
so.sort();
p('sort ' + show(so));

// Holes see the prototype chain.
Array.prototype[1] = 'proto';
p('proto ' + h[1] + ' ' + h.indexOf('proto') + ' ' + h.includes('proto') + ' ' + h.join());
var mapped = h.map(function (v) {
  return v;
});
p('proto map ' + show(mapped));
var shifted = [0, , 2];
shifted.shift();
p('proto shift ' + show(shifted) + ' own ' + shifted.hasOwnProperty(0));
delete Array.prototype[1];
p('after delete ' + h[1]);

// delete makes a hole without changing the length.
var dl = [1, 2, 3];
delete dl[1];
p('delete ' + show(dl) + ' ' + delete dl[10]);
delete dl[2];
p('delete last ' + show(dl));
