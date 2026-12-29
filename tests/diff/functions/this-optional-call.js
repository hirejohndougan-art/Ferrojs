// Optional calls keep the base object as `this` (side-this-corpus).
// FerroJS skips this file until optional chaining is supported.
var obj = {
  name: "obj",
  get: function () {
    return this === undefined ? "undefined" : this === globalThis ? "global" : this.name;
  },
};
print(obj?.get() + " " + obj.get?.() + " " + obj?.["get"]?.());
print((obj?.get)() + " " + (0, obj?.get)());
var missing = null;
print(missing?.get() === undefined);
