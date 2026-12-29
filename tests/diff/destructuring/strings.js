// Array patterns over strings iterate code points, not code units
// (String.prototype[@@iterator], ECMAScript 22.1.3.36).
function show(...a) {
  let s = '';
  for (let i = 0; i < a.length; i++) s += (i ? ' ' : '') + String(a[i]);
  print(s);
}
{
  const [a] = '';
  show('empty', a);
  const [c1, c2, ...more] = 'a\u{1F600}bc';
  show('code points', c1, c2.length, c2.codePointAt(0), more.length, more.join(''));
  const [...all] = 'abc';
  show('rest', Array.isArray(all), all.length, all.join('-'));
  const [lone] = String.fromCharCode(0xd800) + 'x';
  show('lone surrogate', lone.length, lone.charCodeAt(0));
}
{
  let x, y;
  [x, y] = 'xy';
  show('assign', x, y);
  try {
    throw 'pq';
  } catch ([p, q]) {
    show('catch', p, q);
  }
  const f = function ([first], ...[second]) {
    return first + second;
  };
  show('params', f('ab', 'cd'));
}
{
  const s = new String('wrapped');
  const [w, r] = s;
  show('wrapper', w, r);
}
