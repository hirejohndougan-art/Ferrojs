// Array literals, spread and rest parameters (task 1.12b).
function show(a) {
  let s = a.length + ':';
  for (let i = 0; i < a.length; i++) s += (i in a ? a[i] : '-') + ';';
  return s;
}
print(show([1, , 'x', ...[2, , 3], ...'h😀i']));
function f(a, b = a, ...rest) {
  return a + ',' + b + ' ' + show(rest);
}
print(f(1));
print(f(...[1, 2], ...'xy', 3));
print(f.length);
function Point(...xs) {
  this.xs = xs;
}
print(show(new Point(...[4, 5]).xs));
for (let i = 0; i < 4; i++) {
  const v = i === 0 ? undefined : i === 1 ? null : i === 2 ? 3 : {};
  try {
    print(show([...v]));
  } catch (e) {
    print(e instanceof TypeError);
  }
}
