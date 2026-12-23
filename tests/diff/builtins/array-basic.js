// Array constructor, Array.isArray, Array.of and Array.prototype's
// non-callback methods (task 1.13f). No Function.prototype.call yet:
// generic receivers borrow the methods as own properties.
function p(x) {
  print(String(x));
}

// Constructor forms.
p(Array().length + ' ' + Array(3).length + ' ' + new Array(1, 2).join());
p(Array('x')[0] + ' ' + new Array(0).length + ' ' + (Array(2)[0] === undefined));
try {
  Array(-1);
} catch (e) {
  p(e.name);
}
try {
  new Array(1.5);
} catch (e) {
  p(e.name);
}
p(Array.isArray([]) + ' ' + Array.isArray({ length: 0 }) + ' ' + Array.isArray(Array.prototype));
p(Array.of(7, 8, 9).join('|') + ' ' + Array.of().length);
p([].constructor === Array);

// push, pop, shift, unshift.
var a = [1, 2, 3];
p(a.push(4, 5) + ' ' + String(a));
p(a.pop() + ' ' + a.shift() + ' ' + String(a));
p(a.unshift(0, 1) + ' ' + String(a));
p([].pop() + ' ' + [].shift() + ' ' + [].push());

// slice, splice, concat.
p([[1, 2, 3, 4, 5].slice(1, -1), [1, 2, 3].slice(), [1, 2, 3].slice(-2)].join(' / '));
var b = [1, 2, 3, 4, 5];
p([b.splice(1, 2, 'x'), b].join(' / '));
p([b.splice(1, 0, 7, 8, 9), b].join(' / '));
p([b.splice(-2), b].join(' / '));
p([b.splice(), b.length].join(' / '));
p([1, 2].concat([3, 4], 5, [[6, 7]]).length + ' ' + String([1].concat('a', null)));

// Searching.
var s = [1, 2, NaN, 2, undefined];
p(s.indexOf(2) + ' ' + s.lastIndexOf(2) + ' ' + s.indexOf(NaN) + ' ' + s.includes(NaN));
p(s.indexOf(2, 2) + ' ' + s.indexOf(1, -2) + ' ' + s.lastIndexOf(2, -3) + ' ' + s.includes(undefined));
p([0].indexOf(-0) + ' ' + [-0].includes(0) + ' ' + [1, , 3].includes(undefined) + ' ' + [1, , 3].indexOf(undefined));

// join, toString, reverse, fill, at.
p([1, [2, [3, 4]], null, undefined, true].join('-'));
p([, , 1, , ].join('|') + ' ' + [1, 2].toString() + ' ' + String([[]]));
p(String([1, 2, 3].reverse()) + ' ' + [1, , 3, , ].reverse().length);
p([[1, 2, 3, 4].fill(0, 1, -1), [1, 2, 3].fill(9), Array(3).fill('a')].join(' '));
p([1, 2, 3].at(-1) + ' ' + [1, 2, 3].at(5) + ' ' + [1, 2, 3].at(0));

// Sparse arrays: only the present elements cost anything.
var sp = [];
sp[1000000] = 'end';
sp[5] = 'five';
p(sp.indexOf('end') + ' ' + sp.lastIndexOf('five') + ' ' + sp.includes(undefined));
sp.reverse();
p(sp[0] + ' ' + sp[999995] + ' ' + sp.length);
p(sp.shift() + ' ' + sp[999994] + ' ' + sp.length);
p(sp.unshift('a', 'b') + ' ' + sp[999996] + ' ' + (4 in sp));
p(sp.slice(999990).length + ' ' + sp.splice(3, 999990).length + ' ' + sp.length + ' ' + String(sp));

// Generic receivers: an array-like object.
var o = { length: 2, 0: 'a', 1: 'b' };
o.push = Array.prototype.push;
o.join = Array.prototype.join;
o.reverse = Array.prototype.reverse;
o.pop = Array.prototype.pop;
p(o.push('c') + ' ' + o.length + ' ' + o.join());
p(o.reverse().join() + ' ' + o.pop() + ' ' + o.length + ' ' + (2 in o));

// Elements with a toString of their own.
var t = { toString: function () { return 'T'; } };
p([t, t].join() + ' ' + [1, t].indexOf(t));

// Assigning `length` from script (ArraySetLength).
var len = [1, 2, 3, 4];
len.length = 2;
p(String(len) + ' ' + len.length);
len.length = 5;
p(len.length + ' ' + (3 in len));
try {
  len.length = -1;
} catch (e) {
  p(e.name);
}
var frozen = Object.freeze([1, 2]);
frozen.length = 0;
p(frozen.length);
(function () {
  'use strict';
  try {
    frozen.length = 0;
  } catch (e) {
    p(e.name);
  }
})();
