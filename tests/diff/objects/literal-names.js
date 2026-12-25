// Function names under computed keys (SetFunctionName at run time).

var sym = Symbol('described');
var named = {
  ['comp' + 'uted']: function () {},
  [sym]: function () {},
  [Symbol()]: function () {},
  ['arr' + 'ow']: () => {},
  ['meth' + 'od']() {},
  get ['get' + 'ter']() { return 0; },
  set ['set' + 'ter'](x) {},
  [1 + 1]: function () {},
  [sym.description + 'Class']: class {},
  ['kept']: function own() {},
};
var symbols = Object.getOwnPropertySymbols(named);
print([named.computed.name, named[symbols[0]].name, '[' + named[symbols[1]].name + ']',
  named.arrow.name, named.method.name, named[2].name, named.describedClass.name,
  named.kept.name].join('|'));
print(Object.getOwnPropertyDescriptor(named, 'getter').get.name + '|' +
  Object.getOwnPropertyDescriptor(named, 'setter').set.name);
