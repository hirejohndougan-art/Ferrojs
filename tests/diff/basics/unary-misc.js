// typeof, delete, void, in, the comma operator, and the unary numeric
// operators across primitive types. Written without array literals so it
// runs before task 1.12b.

print(typeof undefined + ' ' + typeof null + ' ' + typeof true + ' ' + typeof 1 + ' ' + typeof 'a');
print(typeof {} + ' ' + typeof function () {} + ' ' + typeof (() => 1) + ' ' + typeof print);
// typeof an unresolvable reference does not throw; reading it does.
print(typeof notDeclaredAnywhere);
try {
  notDeclaredAnywhere;
} catch (e) {
  print(e.name);
}
// typeof a let binding in its temporal dead zone throws.
try {
  typeof later;
  let later = 1;
} catch (e) {
  print('tdz ' + e.name);
}

// delete on properties and on non-references.
const o = { a: 1, b: 2 };
print(delete o.a + ' ' + ('a' in o) + ' ' + delete o.zz + ' ' + delete o['b'] + ' ' + ('b' in o));
print(delete 1 + ' ' + typeof o);

// void evaluates its operand.
let side = 0;
print(void 0 + '|' + void (side = 5) + '|' + side);

// in: own and inherited keys through a constructor's prototype, numeric keys.
function Base() {
  this.own = 2;
}
Base.prototype.inherited = 1;
const child = new Base();
child[3] = 'x';
print(
  ('own' in child) + ' ' + ('inherited' in child) + ' ' + ('missing' in child) + ' ' +
    (3 in child) + ' ' + ('3' in child)
);
try {
  'x' in 5;
} catch (e) {
  print('in ' + e.name);
}

// The comma operator returns its last operand and evaluates left to right.
let seq = '';
const c = ((seq += '1'), (seq += '2'), seq.length * 10);
print(c + ' ' + seq);

// Unary + and - convert; ! and !! give booleans; ~ goes through ToInt32.
const inputs = {
  0: undefined,
  1: null,
  2: true,
  3: false,
  4: '',
  5: ' 42 ',
  6: '0x1f',
  7: '1e3',
  8: 'abc',
  9: -0,
  10: 2 ** 32 + 5,
  11: -2.7,
  12: '-0',
  13: '0b101',
  14: '0o17',
  15: Infinity,
  16: 2 ** 31,
  17: -(2 ** 31) - 1,
};
for (let i = 0; i < 18; i++) {
  const x = inputs[i];
  print(String(x) + ' ' + +x + ' ' + -x + ' ' + !x + ' ' + !!x + ' ' + ~x);
}
print(1 / -+0);
print(1 / +-0);
print(1 / -'0');

// ++ and -- convert to a number first.
let s = '5';
s++;
let t = '5';
const before = t--;
print(s + ' ' + typeof s + ' ' + t + ' ' + before + ' ' + typeof before);
let u = null;
u++;
let w;
w--;
let b = true;
b++;
print(u + ' ' + w + ' ' + b);

// Prefix and postfix on properties.
const cnt = { n: 1 };
const post = cnt.n++;
const pre = ++cnt.n;
cnt['n']--;
print(post + ' ' + pre + ' ' + cnt.n);
