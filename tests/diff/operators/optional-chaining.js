// Optional chaining: short-circuits the whole chain on null/undefined,
// evaluates the base once, keeps `this` for calls, and does not protect
// a later plain member access.
var calls = '';
function t(v) {
  calls += (calls === '' ? '' : ',') + String(v);
  return v;
}
function flush(label) {
  print(label + ' [' + calls + ']');
  calls = '';
}

var o = { a: { b: { c: 42 } }, f: function () { return 'called'; }, n: null };
print('opt ' + o?.a?.b?.c);
print('opt missing ' + o?.x?.y);
print('opt null ' + o.n?.deep);
print('opt index ' + o?.['a']?.['b']?.c);
print('opt call ' + o.f?.());
print('opt call missing ' + o.g?.());
var nothing = null;
print('opt short ' + nothing?.a.b.c.d);
print('opt short call ' + nothing?.(t('arg')));
flush('opt short calls');
var count = 0;
var cnt = { get p() { count++; return { q: 1 }; } };
print('opt once ' + cnt?.p?.q + ' ' + count);
try {
  var bad = { a: undefined };
  print(bad.a?.b.c);
  print(bad.x.y);
} catch (e) {
  print('opt throw ' + e.name);
}
print('opt this ' + ({ v: 7, m: function () { return this.v; } }).m?.());
