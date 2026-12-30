// The element moves of shift, unshift and splice (§23.1.3.27, .31, .37)
// on dense arrays long enough for the in-store fast path (more than 16
// elements), with objects and strings among the moved values so a
// collection in between would notice a value lost or left stale.
function p(x) {
  print(String(x));
}
function show(a) {
  var parts = [];
  for (var i = 0; i < a.length; i++) {
    var v = a[i];
    parts.push(!(i in a) ? '_' : typeof v === 'object' && v !== null ? 'o' + v.id : String(v));
  }
  return a.length + ':[' + parts.join(',') + ']';
}
function mixed(n) {
  var a = [];
  for (var i = 0; i < n; i++) {
    a.push(i % 3 === 0 ? { id: i } : i % 3 === 1 ? 's' + i : i);
  }
  return a;
}
function churn() {
  // Garbage to make collections likely while moved values are live.
  var g = [];
  for (var i = 0; i < 2000; i++) g.push({ i: i, s: 'g' + i });
  return g.length;
}

// shift: down by one, the first value returned.
var a = mixed(24);
var first = a.shift();
churn();
p(first.id + ' ' + show(a));

// Drain a long array from the front.
var q = mixed(40);
var seen = 0;
while (q.length) {
  var v = q.shift();
  seen += typeof v === 'object' ? v.id : typeof v === 'string' ? v.length : v;
  if (q.length % 10 === 0) churn();
}
p('drained ' + seen + ' ' + show(q));

// unshift: up by one and by several, growing the store.
var u = mixed(20);
p(u.unshift('a') + ' ' + show(u));
p(u.unshift('b', { id: 99 }, 'c') + ' ' + show(u));
churn();
p(show(u));

// splice: delete fewer than insert (move up), more than insert (move
// down), equal (no move), and from a negative start.
var s = mixed(30);
p(show(s.splice(5, 2, 'x', 'y', 'z', 'w')) + ' ' + show(s));
p(show(s.splice(3, 6, 'k')) + ' ' + show(s));
p(show(s.splice(10, 3, 1, 2, 3)) + ' ' + show(s));
p(show(s.splice(-4, 2)) + ' ' + show(s));
churn();
p(show(s));

// Many small moves in a loop: unshift then shift back.
var r = mixed(50);
for (var i = 0; i < 200; i++) {
  r.unshift(i);
  r.splice(25, 1);
  r.push(r.shift());
}
churn();
p(show(r));

// Holes stay holes when the elements around them move.
var h = mixed(20);
delete h[4];
delete h[11];
h.shift();
p(show(h));
h.unshift('n');
p(show(h));
h.splice(2, 0, 'm');
p(show(h));

// A frozen array refuses every move, and a non-writable length refuses
// the length change after the moves.
var f = Object.freeze(mixed(20));
try {
  f.shift();
} catch (e) {
  p(e.constructor.name + ' ' + show(f));
}
try {
  f.unshift(1);
} catch (e) {
  p(e.constructor.name + ' ' + show(f));
}
var nw = mixed(20);
Object.defineProperty(nw, 'length', { writable: false });
try {
  nw.shift();
} catch (e) {
  p(e.constructor.name + ' ' + show(nw));
}

// A prototype element below the length takes the generic path.
var pa = mixed(20);
delete pa[7];
Array.prototype[7] = 'proto';
pa.shift();
p(show(pa) + ' ' + pa.hasOwnProperty(6));
delete Array.prototype[7];

// A non-extensible array can still shift (elements move into existing
// slots), but can't grow.
var ne = Object.preventExtensions(mixed(20));
ne.shift();
p(show(ne));
try {
  ne.unshift(0);
} catch (e) {
  p(e.constructor.name + ' ' + show(ne));
}
