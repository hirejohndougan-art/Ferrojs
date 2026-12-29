// How `this` is bound (ECMAScript OrdinaryCallBindThis, side-this-corpus):
// sloppy functions box primitives and use the global object for
// undefined/null, strict functions take the value as it is, arrows close
// over the enclosing `this`, and `new` ignores a bound `this`.

var globalObj = this;
print(typeof globalObj + " " + (globalObj === globalThis));

// Plain calls.
function sloppyThis() {
  return this;
}
function strictThis() {
  "use strict";
  return this;
}
print(sloppyThis() === globalThis);
print(strictThis() === undefined);

// Primitive receivers: boxed when sloppy, kept when strict.
var vals = [1, "s", true, Symbol.iterator];
for (var i = 0; i < vals.length; i++) {
  var v = vals[i];
  var boxed = sloppyThis.call(v);
  var kept = strictThis.call(v);
  print(
    typeof boxed + " " + (boxed instanceof Object) + " " +
    typeof kept + " " + (kept === v) + " " + (boxed.valueOf() === v)
  );
}
print(sloppyThis.call(null) === globalThis);
print(sloppyThis.call(undefined) === globalThis);
print(strictThis.call(null) === null);
print(strictThis.call(undefined) === undefined);
print(sloppyThis.apply(null) === globalThis);
print(strictThis.apply(7) === 7);

// Boxing makes a fresh wrapper each call.
print(sloppyThis.call(1) === sloppyThis.call(1));

// Methods on primitives through prototypes.
Number.prototype.sloppyType = function () {
  return typeof this;
};
Number.prototype.strictType = function () {
  "use strict";
  return typeof this;
};
print((5).sloppyType() + " " + (5).strictType());
String.prototype.strictSelf = function () {
  "use strict";
  return this;
};
print("ab".strictSelf() === "ab");
delete Number.prototype.sloppyType;
delete Number.prototype.strictType;
delete String.prototype.strictSelf;

// Method calls and extracted methods.
var obj = {
  name: "obj",
  get: function () {
    return this === undefined ? "undefined" : this === globalThis ? "global" : this.name;
  },
  getStrict: function () {
    "use strict";
    return this === undefined ? "undefined" : this.name;
  },
};
print(obj.get() + " " + obj["get"]() + " " + obj.getStrict());
var extracted = obj.get;
var extractedStrict = obj.getStrict;
print(extracted() + " " + extractedStrict());
print((obj.get)() + " " + (0, obj.get)() + " " + (obj.getStrict = obj.getStrict)());
var other = { name: "other", get: obj.get };
print(other.get());

// Nested objects use the nearest base.
var outer = { name: "outer", inner: { name: "inner", get: obj.get } };
print(outer.inner.get());

// Arrows close over `this`.
var holder = {
  name: "holder",
  arrow: function () {
    var f = () => this.name;
    return f();
  },
  arrowIgnoresCall: function () {
    var f = () => this.name;
    return f.call({ name: "ignored" }) + " " + f.apply({ name: "ignored" }) + " " + f.bind({ name: "ignored" })();
  },
  nested: function () {
    return (() => () => () => this.name)()()();
  },
  later: function () {
    var self = this;
    return function () {
      return (this === globalThis) + " " + self.name;
    };
  },
};
print(holder.arrow());
print(holder.arrowIgnoresCall());
print(holder.nested());
print(holder.later()());
var topArrow = () => this;
print(topArrow() === globalThis);
print(topArrow.call({}) === globalThis);

// Arrow `this` is fixed when the arrow is created.
function makeArrow() {
  return () => this;
}
var a1 = makeArrow.call({ id: 1 });
var a2 = makeArrow.call({ id: 2 });
print(a1().id + " " + a2().id + " " + a1.call({ id: 3 }).id);

// bind fixes `this` once; later binds and calls can't change it.
function who() {
  return this.id;
}
var b1 = who.bind({ id: "first" });
var b2 = b1.bind({ id: "second" });
print(b1() + " " + b2() + " " + b1.call({ id: "call" }));
var holder2 = { id: "method", b: b1 };
print(holder2.b());

// new ignores the bound `this` but still makes a fresh object.
function Ctor() {
  this.made = true;
  return undefined;
}
var BoundCtor = Ctor.bind({ id: "bound" });
var made = new BoundCtor();
print(made.made + " " + (made.id === undefined) + " " + (made instanceof Ctor));

// Constructors: `this` is the new object; an object return replaces it.
function Point(x) {
  this.x = x;
  var self = this;
  this.check = () => this === self;
}
var pt = new Point(4);
print(pt.x + " " + pt.check() + " " + pt.check.call(null));
function ReturnsObject() {
  this.lost = true;
  return { kept: true };
}
var ro = new ReturnsObject();
print(ro.kept + " " + ro.lost);
function ReturnsPrimitive() {
  this.kept = true;
  return 5;
}
print(new ReturnsPrimitive().kept);

// Accessors get the original receiver, even through the prototype chain.
var proto = {
  get self() {
    return this;
  },
  set mark(v) {
    this.marked = v;
  },
};
var child = Object.create(proto);
print(child.self === child);
child.mark = "yes";
print(child.marked + " " + Object.prototype.hasOwnProperty.call(child, "marked") + " " + (proto.marked === undefined));
var desc = Object.getOwnPropertyDescriptor(proto, "self");
print(desc.get.call(42) instanceof Number);

// Callback `thisArg`.
var acc = { total: 0 };
[1, 2, 3].forEach(function (x) {
  this.total += x;
}, acc);
print(acc.total);
var mapped = [1, 2].map(function () {
  return this === globalThis;
});
print(mapped.join(","));
var mappedStrict = [1, 2].map(function () {
  "use strict";
  return this;
}, "t");
print(mappedStrict.join(","));
var mappedArrow = [1].map(() => this === globalThis, { ignored: true });
print(mappedArrow.join(","));

// Generators: `this` is bound when the generator is called.
var genHolder = {
  name: "gen",
  g: function* () {
    yield this.name;
    yield (() => this.name)();
  },
};
var it = genHolder.g();
print(it.next().value + " " + it.next().value);
function* strictGen() {
  "use strict";
  yield this;
}
print(strictGen().next().value === undefined);
print(strictGen.call(3).next().value);

// Classes: bodies are strict, so an extracted method sees undefined.
class Counter {
  constructor() {
    this.n = 0;
    this.arrowInc = () => ++this.n;
  }
  inc() {
    return this === undefined ? "undefined" : ++this.n;
  }
  static who() {
    return this === Counter;
  }
}
var c = new Counter();
var inc = c.inc;
print(c.inc() + " " + inc());
var arrowInc = c.arrowInc;
print(arrowInc() + " " + arrowInc.call({ n: 100 }) + " " + c.n);
print(Counter.who() + " " + (0, Counter.who)());

// Class field initializers see the instance; static ones see the class.
class Fields {
  self = this;
  static staticSelf = this;
}
var fi = new Fields();
print((fi.self === fi) + " " + (Fields.staticSelf === Fields));

// Derived constructors: `this` exists only after super().
class Base {
  constructor() {
    this.fromBase = this.constructor.name;
  }
  whoAmI() {
    return "base:" + this.tag;
  }
}
class Derived extends Base {
  constructor() {
    var before;
    try {
      this.early = 1;
      before = "no error";
    } catch (e) {
      before = e.name;
    }
    var getThis = () => this;
    try {
      getThis();
    } catch (e) {
      before += " " + e.name;
    }
    super();
    this.tag = "derived";
    print(before + " " + (getThis() === this));
  }
  whoAmI() {
    return "derived/" + super.whoAmI();
  }
}
var d = new Derived();
print(d.fromBase + " " + d.whoAmI());
class CallsSuperTwice extends Base {
  constructor() {
    super();
    try {
      super();
    } catch (e) {
      print("second super: " + e.name);
    }
  }
}
new CallsSuperTwice();

// super property access keeps the current `this` as receiver, even in a
// borrowed method (super follows the method's home object).
class Greeter {
  greet() {
    return "hi " + this.name;
  }
}
class SubGreeter extends Greeter {
  greet() {
    return super.greet() + "!";
  }
}
var sg = new SubGreeter();
sg.name = "sub";
print(sg.greet());
var borrower = { name: "borrower", greet: SubGreeter.prototype.greet };
print(borrower.greet());

// A nested sloppy function called plainly gets the global object.
function outerFn() {
  function innerFn() {
    return this === globalThis;
  }
  return innerFn();
}
print(outerFn.call({}));
