// Array length: the setter truncates and grows, ToUint32 checks, and
// non-writable length (ArraySetLength, §10.4.2.4).
function p(x) {
  print(String(x));
}
function show(a) {
  var parts = [];
  for (var i = 0; i < a.length; i++) parts.push(i in a ? String(a[i]) : '_');
  return a.length + ':[' + parts.join(',') + ']';
}

var a = [1, 2, 3, 4, 5];
a.length = 2;
p(show(a) + ' ' + (3 in a));
a.length = 4;
p(show(a));
a[9] = 'x';
p(show(a));
a.length = '3';
p(show(a));
a.length = 3.0;
p(show(a));

var bad = [1.5, -1, 4294967296, NaN, 'abc', Infinity];
for (var i = 0; i < bad.length; i++) {
  try {
    var t = [];
    t.length = bad[i];
    p('no error ' + t.length);
  } catch (e) {
    p(String(bad[i]) + ' ' + e.name);
  }
}
var big = [];
big.length = 4294967295;
p(big.length);
try {
  big.push(1);
} catch (e) {
  p('push ' + e.name + ' ' + big.length + ' ' + big[4294967295]);
}

// Index 2^32 - 2 is the last array index; 2^32 - 1 is a plain property.
var c = [];
c[4294967294] = 'last';
p(c.length);
var d = [];
d[4294967295] = 'not an index';
p(d.length + ' ' + d[4294967295]);
d['01'] = 'string key';
p(d.length + ' ' + Object.keys(d).join());

// Length from an object with valueOf: converted twice, both times seen.
var calls = 0;
var e2 = [1, 2, 3];
e2.length = {
  valueOf: function () {
    calls++;
    return 1;
  },
};
p(show(e2) + ' calls=' + calls);

// The conversion runs before the old length is read: script in valueOf
// that freezes the array or grows it is seen.
var fz = [1, 2, 3];
fz.length = {
  valueOf: function () {
    Object.freeze(fz);
    return 0;
  },
};
p(show(fz));
var gr = [1];
gr.length = {
  valueOf: function () {
    gr[4] = 'late';
    return 2;
  },
};
p(show(gr));
var viaDefine = [1, 2, 3];
Object.defineProperty(viaDefine, 'length', { value: '1' });
p(show(viaDefine));

// Non-writable length.
var f = [1, 2, 3];
Object.defineProperty(f, 'length', { writable: false });
f.length = 0;
p(show(f));
f[5] = 'y';
p(show(f) + ' ' + f[5]);
try {
  f.push(4);
} catch (e) {
  p('push ' + e.name + ' ' + show(f));
}
try {
  f.pop();
} catch (e) {
  p('pop ' + e.name + ' ' + show(f));
}
(function () {
  'use strict';
  try {
    f.length = 1;
  } catch (e) {
    p('strict set ' + e.name);
  }
  try {
    f[7] = 1;
  } catch (e) {
    p('strict index ' + e.name);
  }
})();

// A non-configurable element stops truncation at that element.
var g = [1, 2, 3, 4];
Object.defineProperty(g, 1, { value: 'fixed', configurable: false });
g.length = 0;
p(show(g));
(function () {
  'use strict';
  try {
    g.length = 0;
  } catch (e) {
    p('strict ' + e.name + ' ' + show(g));
  }
})();

// defineProperty on length.
var h = [1, 2, 3];
Object.defineProperty(h, 'length', { value: 1 });
p(show(h));
try {
  Object.defineProperty(h, 'length', { value: -1 });
} catch (e) {
  p('define ' + e.name);
}
var desc = Object.getOwnPropertyDescriptor(h, 'length');
p(desc.value + ' ' + desc.writable + ' ' + desc.enumerable + ' ' + desc.configurable);
try {
  Object.defineProperty(h, 'length', { get: function () {} });
} catch (e) {
  p('accessor ' + e.name);
}

// Frozen and sealed arrays.
var fr = Object.freeze([1, 2]);
fr[0] = 9;
fr.length = 0;
p(show(fr) + ' ' + Object.isFrozen(fr));
var se = Object.seal([1, 2]);
se[0] = 9;
se[2] = 3;
se.length = 1;
p(show(se) + ' ' + Object.isSealed(se));
var ne = Object.preventExtensions([1, 2]);
ne[5] = 1;
ne.length = 1;
p(show(ne));
