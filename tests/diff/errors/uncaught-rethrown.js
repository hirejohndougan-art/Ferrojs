// A catch that throws a different error: the new one is what escapes.
function parse(text) {
  if (text === '') throw new SyntaxError('empty');
  return text;
}
function load(text) {
  try {
    return parse(text);
  } catch (e) {
    print('caught ' + e.name);
    throw new TypeError('could not load: ' + e.message);
  }
}
print(load('ok'));
load('');
print('never printed');
