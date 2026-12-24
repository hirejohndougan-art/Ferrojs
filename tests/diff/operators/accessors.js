// Getters and setters in object literals: `this`, inheritance through the
// prototype chain, shadowing, and their interaction with operators.
var log = '';
function note(s) {
  log += (log === '' ? '' : '|') + s;
}
var temp = {
  _c: 25,
  get f() {
    note('get f');
    return this._c * 9 / 5 + 32;
  },
  set f(v) {
    note('set f ' + v);
    this._c = (v - 32) * 5 / 9;
  },
  get c() {
    return this._c;
  }
};
print('get ' + temp.f);
temp.f = 212;
print('after set ' + temp.c);
temp.c = 0;
print('no setter ' + temp.c);
print('log ' + log);

var base = {
  get name() {
    return 'base:' + this.id;
  },
  set name(v) {
    this.id = v + '!';
  }
};
function Derived() {}
Derived.prototype = base;
var derived = new Derived();
derived.id = 'd';
print('inherited get ' + derived.name);
derived.name = 'xy';
print('inherited set ' + derived.id + ' ' + base.id);

var counter = {
  n: 0,
  get next() {
    return ++this.n;
  }
};
print('stateful ' + counter.next + ' ' + counter.next + ' ' + counter.next);
print('in op ' + ('next' in counter));

var computedKey = 'dyn';
var dyn = {
  get [computedKey + 'amic']() {
    return 'computed getter';
  }
};
print('computed ' + dyn.dynamic);

var only = {
  set v(x) {
    this.stored = x;
  }
};
only.v = 3;
print('setter only ' + only.v + ' ' + only.stored);

var arith = {
  get x() {
    return 10;
  }
};
print('arith ' + (arith.x + 1) + ' ' + arith.x * arith.x + ' ' + -arith.x);


var thrower = {
  get bad() {
    throw new RangeError('nope');
  }
};
try {
  print(thrower.bad);
} catch (e) {
  print('getter throws ' + e.name);
}

var lazy = {
  get value() {
    var v = 'computed once';
    note('lazy');
    return v;
  }
};
log = '';
var v1 = lazy.value;
var v2 = lazy.value;
print('lazy ' + v1 + ';' + v2 + ' ' + log);
