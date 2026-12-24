// The native error constructors and their objects (ECMA-262 §20.5):
// name, message, cause, toString and the prototype chain.
function describe(e) {
  return e.name + '|' + e.message + '|' + String(e);
}

// Each constructor, with and without `new`.
function each(f) {
  f('Error', Error);
  f('TypeError', TypeError);
  f('RangeError', RangeError);
  f('ReferenceError', ReferenceError);
  f('SyntaxError', SyntaxError);
  f('EvalError', EvalError);
  f('URIError', URIError);
}
each(function (name, C) {
  var a = new C('with new');
  var b = C('without new');
  var line = name + ': ' + typeof C + ' ' + C.name + ' ' + C.length;
  line += ' ' + describe(a) + ' ' + describe(b);
  line += ' ' + (a instanceof C) + ' ' + (b instanceof C);
  line += ' ' + (a instanceof Error) + ' ' + (a.constructor === C);
  line += ' ' + (C.prototype.name === name) + ' ' + (C.prototype.message === '');
  line += ' ' + (C.prototype instanceof Error || C === Error);
  print(line);
});

// Sibling types are unrelated.
var t = new TypeError('t');
print(
  (t instanceof RangeError) + ' ' + (t instanceof ReferenceError) + ' ' +
    (t instanceof SyntaxError) + ' ' + (new RangeError('r') instanceof TypeError)
);

// One toString is shared by every error prototype.
print(Error.prototype.toString === TypeError.prototype.toString);
print(RangeError.prototype.toString === URIError.prototype.toString);

// Message handling: absent, undefined, empty, numbers, booleans.
print(describe(new Error()));
print(describe(new Error(undefined)));
print(describe(new Error('')));
print(describe(new Error(42)));
print(describe(new Error(-0)));
print(describe(new Error(1.5e21)));
print(describe(new Error(true)));
print(describe(new Error(null)));
print(new Error().message === '');
print(new Error(undefined).message === Error.prototype.message);
print(new Error(42).message === '42');
print(describe(new TypeError('line one\nline two')));

// toString uses name and message, whichever are present.
var e = new Error('m');
e.name = '';
print('[' + String(e) + ']');
e = new Error('');
e.name = 'OnlyName';
print('[' + String(e) + ']');
e = new Error('');
e.name = '';
print('[' + String(e) + ']');
e = new RangeError('kept');
e.name = 'Renamed';
print(String(e) + ' ' + (e instanceof RangeError));
e = new Error('first');
e.message = 'second';
print(String(e));
e = new Error('x');
e.name = undefined;
print(String(e));

// cause (ES2022): only an options object with a cause property adds one.
print(new Error('a', { cause: 5 }).cause);
print(new TypeError('a', { cause: 'why' }).cause);
var inner = new RangeError('inner');
var outer = new Error('outer', { cause: inner });
print((outer.cause === inner) + ' ' + outer.cause.name);
print('cause' in new Error('a'));
print('cause' in new Error('a', {}));
print('cause' in new Error('a', { cause: undefined }));
print(new Error('a', { cause: undefined }).cause);

// Errors are ordinary objects: identity, extra properties.
print(new Error('m') == new Error('m'));
var tagged = new TypeError('tagged');
tagged.code = 404;
tagged.detail = { field: 'x' };
print(tagged.code + ' ' + tagged.detail.field + ' ' + tagged.name);

// An error as a prototype.
function MyError(message) {
  this.message = message;
}
MyError.prototype = new Error('proto');
MyError.prototype.name = 'MyError';
var mine = new MyError('own');
print(describe(mine) + ' ' + (mine instanceof MyError) + ' ' + (mine instanceof Error));
var plain = new MyError();
print(plain.message === undefined);

// Thrown errors are caught as the same object.
var thrown = new SyntaxError('s');
try {
  throw thrown;
} catch (caught) {
  print((caught === thrown) + ' ' + describe(caught));
}
