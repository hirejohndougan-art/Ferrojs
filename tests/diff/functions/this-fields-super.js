// `this` in arrows inside class field initializers, and `super` in object
// literal methods (side-this-corpus). FerroJS skips this file until both
// are supported.
class Fields {
  arrow = () => this;
  nested = () => () => this.tag;
  tag = "fields";
  static staticArrow = () => this;
}
var fi = new Fields();
print((fi.arrow() === fi) + " " + fi.nested()() + " " + (Fields.staticArrow() === Fields));
print(fi.arrow.call(null) === fi);

var superProto = {
  greet() {
    return "hi " + this.name;
  },
};
var superObj = {
  __proto__: superProto,
  name: "sub",
  greet() {
    return super.greet() + "!";
  },
};
print(superObj.greet());
var borrower = { name: "borrower", greet: superObj.greet };
print(borrower.greet());
