// The delete operator beyond the basics (§13.5.1): non-configurable
// properties in sloppy and strict code, bindings, arrays and their holes,
// string and wrapper indices, arguments objects, accessors, prototypes,
// built-in properties, null and undefined bases, optional chains, and the
// order in which the operand is evaluated.

function show(label, f) {
  try {
    print(label + ' ' + f());
  } catch (e) {
    print(label + ' threw ' + e.name);
  }
}

// Non-configurable own properties: false in sloppy code, TypeError in
// strict code, and the property stays.
var fixed = {};
Object.defineProperty(fixed, 'k', { value: 1, configurable: false });
show('sloppy non-configurable', function () {
  return delete fixed.k + ' ' + fixed.k;
});
show('strict non-configurable', function () {
  'use strict';
  return delete fixed.k;
});
print('still there ' + fixed.k + ' ' + ('k' in fixed));
show('strict computed non-configurable', function () {
  'use strict';
  var key = 'k';
  return delete fixed[key];
});

// Configurable but non-writable: delete still succeeds.
var ro = {};
Object.defineProperty(ro, 'r', { value: 2, writable: false, configurable: true });
show('non-writable configurable', function () {
  'use strict';
  return delete ro.r + ' ' + ('r' in ro);
});

// Frozen and sealed objects refuse; preventExtensions alone does not.
var frozen = Object.freeze({ f: 1 });
var sealed = Object.seal({ s: 1 });
var closed = Object.preventExtensions({ p: 1 });
show('frozen sloppy', function () {
  return delete frozen.f;
});
show('sealed strict', function () {
  'use strict';
  return delete sealed.s;
});
show('non-extensible', function () {
  'use strict';
  return delete closed.p + ' ' + ('p' in closed) + ' ' + Object.isExtensible(closed);
});
show('frozen missing key', function () {
  'use strict';
  return delete frozen.nothing;
});

// Deleting an own property reveals the inherited one; deleting through a
// child never touches the prototype.
var base = { shared: 'proto', onlyProto: 1 };
var derived = Object.create(base);
derived.shared = 'own';
print('shadow ' + derived.shared + ' ' + delete derived.shared + ' ' + derived.shared);
print('inherited ' + delete derived.onlyProto + ' ' + derived.onlyProto + ' ' + base.onlyProto);

// Accessor properties are removed without calling the getter or setter.
var calls = 0;
var acc = {
  get g() {
    calls++;
    return 1;
  },
  set g(v) {
    calls++;
  },
};
print('accessor ' + delete acc.g + ' ' + ('g' in acc) + ' calls ' + calls);
var fixedAcc = {};
Object.defineProperty(fixedAcc, 'a', {
  get: function () {
    return 1;
  },
  configurable: false,
});
show('non-configurable accessor', function () {
  'use strict';
  return delete fixedAcc.a;
});

// Arrays: delete leaves a hole and keeps the length; length itself is
// non-configurable.
var arr = [1, 2, 3, 4];
print('array ' + delete arr[1] + ' ' + arr.length + ' ' + (1 in arr) + ' ' + arr[1]);
print('array last ' + delete arr[3] + ' ' + arr.length + ' ' + Object.keys(arr).join(','));
print('array join ' + arr.join('-'));
show('array length sloppy', function () {
  return delete arr.length + ' ' + arr.length;
});
show('array length strict', function () {
  'use strict';
  return delete arr.length;
});
print('array out of range ' + delete arr[100] + ' ' + arr.length);
print('array string index ' + delete arr['0'] + ' ' + (0 in arr));
var frozenArr = Object.freeze([1, 2]);
show('frozen array', function () {
  'use strict';
  return delete frozenArr[0];
});
var counted = [];
counted[5] = 'x';
print('sparse ' + delete counted[5] + ' ' + counted.length + ' ' + Object.keys(counted).length);
var named = [1];
named.extra = 2;
print('array named ' + delete named.extra + ' ' + Object.keys(named).join(','));

// Strings and String wrappers: indices and length are non-configurable.
show('string index sloppy', function () {
  return delete 'abc'[0];
});
show('string index strict', function () {
  'use strict';
  return delete 'abc'[0];
});
show('string length strict', function () {
  'use strict';
  return delete 'abc'.length;
});
show('string out of range', function () {
  'use strict';
  return delete 'abc'[5];
});
show('string method', function () {
  'use strict';
  return delete 'abc'.charAt;
});
var wrapper = new String('hi');
wrapper.extra = 1;
show('wrapper index', function () {
  return delete wrapper[1] + ' ' + wrapper[1];
});
show('wrapper extra', function () {
  'use strict';
  return delete wrapper.extra + ' ' + ('extra' in wrapper);
});
show('number base', function () {
  'use strict';
  return delete (5).toFixed + ' ' + typeof (5).toFixed;
});

// null and undefined bases throw before the delete happens.
show('null base', function () {
  var n = null;
  return delete n.x;
});
show('undefined base computed', function () {
  var u;
  return delete u['x'];
});

// The operand is evaluated left to right, and the key is converted
// to a property key exactly once.
var log = [];
var target = { k1: 1 };
function getTarget() {
  log.push('object');
  return target;
}
function getKey() {
  log.push('key');
  return {
    toString: function () {
      log.push('toString');
      return 'k1';
    },
  };
}
print('order ' + delete getTarget()[getKey()] + ' ' + log.join(',') + ' ' + ('k1' in target));
log = [];
show('order null base', function () {
  var nothing = null;
  return delete nothing[getKey()];
});
print('order null base log ' + log.join(','));

// arguments objects: mapped (sloppy) elements stop tracking the parameter
// once deleted; the length property can be deleted.
(function (a, b) {
  var before = arguments[0];
  print('arguments delete ' + delete arguments[0] + ' ' + (0 in arguments) + ' ' + before);
  a = 'changed';
  print('arguments after ' + arguments[0] + ' ' + arguments.length);
  arguments[0] = 'new';
  print('arguments readd ' + a + ' ' + arguments[0]);
  print('arguments length ' + delete arguments.length + ' ' + arguments.length);
})(1, 2);
(function (a) {
  'use strict';
  print('strict arguments ' + delete arguments[0] + ' ' + a + ' ' + arguments.length);
  try {
    delete arguments.callee;
    print('callee deleted ' + ('callee' in arguments));
  } catch (e) {
    print('callee ' + e.name);
  }
})(9);

// Built-in properties: most are configurable, constants are not.
show('Math.PI', function () {
  return delete Math.PI + ' ' + typeof Math.PI;
});
show('Math.PI strict', function () {
  'use strict';
  return delete Math.PI;
});
show('NaN global', function () {
  return delete globalThis.NaN + ' ' + typeof NaN;
});
show('undefined global strict', function () {
  'use strict';
  return delete globalThis.undefined;
});
show('function length', function () {
  function f(x, y) {}
  return delete f.length + ' ' + f.length + ' ' + f.hasOwnProperty('length');
});
show('function name', function () {
  function nameMe() {}
  return delete nameMe.name + ' ' + JSON.stringify(nameMe.name);
});
show('function prototype', function () {
  'use strict';
  function Ctor() {}
  return delete Ctor.prototype;
});
show('class prototype', function () {
  'use strict';
  class K {}
  return delete K.prototype;
});
show('builtin method', function () {
  var saved = Math.max;
  var r = delete Math.max + ' ' + typeof Math.max + ' ' + ('max' in Math);
  Math.max = saved;
  return r;
});

// Symbol keys and numeric-like keys.
var sym = Symbol('s');
var withSym = {};
withSym[sym] = 1;
withSym[1.5] = 'a';
withSym['-0'] = 'b';
print('symbol ' + delete withSym[sym] + ' ' + (sym in withSym));
print('numeric ' + delete withSym[1.5] + ' ' + delete withSym['-0'] + ' ' + Object.keys(withSym).length);
var zeroKey = { 0: 'zero' };
print('negative zero key ' + delete zeroKey[-0] + ' ' + (0 in zeroKey));

// Delete then re-add moves the key to the end of the order.
var ordered = { x: 1, y: 2, z: 3 };
delete ordered.x;
ordered.x = 4;
print('reorder ' + Object.keys(ordered).join(','));
