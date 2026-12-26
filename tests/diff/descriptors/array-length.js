// The array length property: ArraySetLength through assignment and
// defineProperty, non-writable length, and non-configurable elements.
function tryIt(f) {
  try {
    return 'ok:' + String(f());
  } catch (e) {
    return e.name;
  }
}

const a = [1, 2, 3, 4, 5];
a.length = 2;
print([a.length, a.join(), 2 in a].join(' '));
a.length = 4;
print([a.length, a.join(), 3 in a].join(' '));
print(tryIt(() => { a.length = -1; }));
print(tryIt(() => { a.length = 1.5; }));
print(tryIt(() => { a.length = '3'; return a.length; }));
print(tryIt(() => { a.length = { valueOf() { return 1; } }; return a.length; }));
print(tryIt(() => Object.defineProperty([], 'length', { value: -1 })));
print(tryIt(() => Object.defineProperty([], 'length', { value: 2 ** 32 })));
print(tryIt(() => Object.defineProperty([], 'length', { get() { return 1; } })));
print(tryIt(() => Object.defineProperty([], 'length', { enumerable: true })));

// Non-writable length.
const fixed = [1, 2, 3];
Object.defineProperty(fixed, 'length', { writable: false });
fixed.length = 10;
fixed[5] = 'x';
print([fixed.length, 5 in fixed, fixed.join()].join(' '));
fixed[1] = 'b';
print(fixed.join());
print(tryIt(() => Object.defineProperty(fixed, 'length', { value: 3 }).length));
print(tryIt(() => Object.defineProperty(fixed, 'length', { value: 1 })));
print(tryIt(() => Object.defineProperty(fixed, 'length', { writable: true })));
print(tryIt(() => fixed.push(4)));
print(tryIt(() => fixed.pop()));
print(fixed.join());
(function () {
  'use strict';
  print(tryIt(() => { fixed.length = 0; }));
  print(tryIt(() => { fixed[3] = 1; }));
  print(tryIt(() => { fixed[0] = 'a'; return fixed[0]; }));
})();

// Shrinking stops at a non-configurable element.
const stuck = [1, 2, 3, 4];
Object.defineProperty(stuck, 1, { value: 'two', configurable: false, writable: true, enumerable: true });
stuck.length = 0;
print([stuck.length, stuck.join()].join(' '));
(function () {
  'use strict';
  print(tryIt(() => { stuck.length = 0; }));
  print(stuck.length);
})();
print(tryIt(() => Object.defineProperty(stuck, 'length', { value: 0 })));
print(stuck.length);

// Shrinking with defineProperty and writable:false in one step.
const once = [1, 2, 3];
Object.defineProperty(once, 'length', { value: 1, writable: false });
print([once.length, once.join(), Object.getOwnPropertyDescriptor(once, 'length').writable].join(' '));

// Defining an element past the end grows length; at index 2**32-1 it does not.
const grow = [];
Object.defineProperty(grow, 3, { value: 'd', enumerable: true, configurable: true, writable: true });
print([grow.length, grow.join('-')].join(' '));
grow[4294967295] = 'not an index';
print(grow.length);
grow[4294967294] = 'last';
print(grow.length);
