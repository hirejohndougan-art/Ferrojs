// &&, ||, ??, ?:, optional chaining and the comma operator: values (not
// booleans) are returned, and the right side runs only when needed.
var calls = '';
function t(v) {
  calls += (calls === '' ? '' : ',') + String(v);
  return v;
}
function flush(label) {
  print(label + ' [' + calls + ']');
  calls = '';
}

print('or ' + (t(0) || t('x')));
flush('or calls');
print('or short ' + (t('a') || t('b')));
flush('or short calls');
print('and ' + (t(1) && t(2)));
flush('and calls');
print('and short ' + (t('') && t('never')));
flush('and short calls');
print('nullish ' + (t(null) ?? t('d')));
flush('nullish calls');
print('nullish zero ' + (t(0) ?? t('d')));
flush('nullish zero calls');
print('nullish empty ' + (t('') ?? 'd'));
print('nullish undef ' + (undefined ?? false));
print('mixed ' + ((null || undefined) ?? 'fallback'));
print('mixed 2 ' + (0 || (null ?? 'inner')));
print('values ' + (NaN || null || 0 || 'last'));
print('values 2 ' + (1 && 'two' && 3));

print('ternary ' + (t(true) ? t('yes') : t('no')));
flush('ternary calls');
print('ternary nest ' + (0 ? 'a' : '' ? 'b' : 'c'));
var grade = function (n) {
  return n >= 90 ? 'A' : n >= 80 ? 'B' : n >= 70 ? 'C' : 'F';
};
print('grades ' + grade(95) + grade(85) + grade(75) + grade(10));

var comma = (t(1), t(2), t(3));
print('comma ' + comma);
flush('comma calls');
var i;
var j;
for (i = 0, j = 10; i < j; i += 3, j -= 3) {}
print('comma loop ' + i + ' ' + j);

print('not ' + !0 + ' ' + !'' + ' ' + !'0' + ' ' + !{} + ' ' + !null);
print('double not ' + !!NaN + ' ' + !!-0 + ' ' + !!'false' + ' ' + !!{});
