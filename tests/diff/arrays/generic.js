// Array.prototype methods are generic: they work on any object with a
// length, converting it with ToLength (§7.1.20).
function p(x) {
  print(String(x));
}
function own(o) {
  var keys = Object.keys(o);
  var parts = [];
  for (var i = 0; i < keys.length; i++) parts.push(keys[i] + '=' + String(o[keys[i]]));
  return '{' + parts.join(',') + '}';
}
var AP = Array.prototype;

var like = { 0: 'a', 1: 'b', 2: 'c', length: 3 };
p(AP.join.call(like, '+') + ' ' + AP.indexOf.call(like, 'b') + ' ' + AP.includes.call(like, 'c'));
p(AP.slice.call(like, 1).join() + ' ' + Array.isArray(AP.slice.call(like)));
p(AP.map.call(like, function (x) {
  return x.toUpperCase();
}).join());
p(AP.filter.call(like, function (x) {
  return x !== 'b';
}).join());
p(AP.reduce.call(like, function (a, b) {
  return a + b;
}));
p(AP.at.call(like, -1) + ' ' + AP.lastIndexOf.call(like, 'a'));

// Mutators write length back.
var m = { length: 0 };
p(AP.push.call(m, 'x', 'y') + ' ' + own(m));
p(AP.pop.call(m) + ' ' + own(m));
p(AP.unshift.call(m, 'u') + ' ' + own(m));
p(AP.shift.call(m) + ' ' + own(m));
var r = { 0: 1, 1: 2, 3: 4, length: 4 };
AP.reverse.call(r);
p('reverse ' + own(r));
var sp = { 0: 'a', 1: 'b', 2: 'c', 3: 'd', length: 4 };
p('splice ' + AP.splice.call(sp, 1, 2, 'X').join() + ' ' + own(sp));
var fl = { length: 3 };
AP.fill.call(fl, 0);
p('fill ' + own(fl));
var so = { 0: 'c', 1: 'a', 2: 'b', length: 3 };
AP.sort.call(so);
p('sort ' + own(so));

// ToLength: negatives, fractions, strings, huge values.
p(AP.join.call({ length: -5, 0: 'x' }) === '');
p(AP.join.call({ length: 2.9, 0: 'a', 1: 'b', 2: 'c' }));
p(AP.join.call({ length: '2', 0: 'a', 1: 'b' }));
p(AP.indexOf.call({ length: Infinity, 0: 'q', 1: 'z' }, 'z'));
p(AP.join.call({}) === '' && AP.join.call({ length: undefined }) === '');
var pushed = { length: 2.5 };
AP.push.call(pushed, 'n');
p('push fraction ' + own(pushed));
var neg = { length: -1 };
AP.pop.call(neg);
p('pop negative ' + own(neg));
try {
  AP.push.call({ length: 9007199254740991 }, 1);
} catch (e) {
  p('push past 2^53-1 ' + e.name);
}

// Strings are array-like (read-only).
p(AP.map.call('abc', function (c) {
  return c + c;
}).join());
p(AP.join.call('xyz', '.') + ' ' + AP.indexOf.call('hello', 'l') + ' ' + AP.reverse.call([...'abc']).join(''));
try {
  AP.push.call('abc', 'd');
} catch (e) {
  p('push on string ' + e.name);
}
try {
  AP.reverse.call('abc');
} catch (e) {
  p('reverse on string ' + e.name);
}

// Primitives are boxed; null and undefined throw.
p(AP.join.call(5) === '' && AP.join.call(true) === '');
var names = ['join', 'map', 'push', 'slice', 'indexOf'];
var out = [];
for (var i = 0; i < names.length; i++) {
  try {
    AP[names[i]].call(null, function () {});
    out.push(names[i] + ' ok');
  } catch (e) {
    out.push(names[i] + ' ' + e.name);
  }
}
p(out.join(', '));

// The callback is checked after length is read.
var order = [];
var watched = {
  get length() {
    order.push('length');
    return 0;
  },
};
try {
  AP.forEach.call(watched, 'not callable');
} catch (e) {
  order.push(e.name);
}
p(order.join(' '));

// arguments objects.
(function () {
  p(AP.slice.call(arguments, 1).join() + ' ' + AP.join.call(arguments, '/'));
})(1, 2, 3);
