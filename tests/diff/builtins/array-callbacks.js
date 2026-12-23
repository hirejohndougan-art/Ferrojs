// Array.prototype's callback methods and sort (task 1.13g).
function p(x) {
  print(String(x));
}

var nums = [5, 1, 4, 2, 3];
p(nums.map(function (x, i) { return x * i; }).join());
p(nums.filter(function (x) { return x > 2; }).join());
p(nums.reduce(function (a, b) { return a + b; }));
p(nums.reduceRight(function (a, b) { return a + '-' + b; }));
p(nums.some(function (x) { return x === 4; }) + ' ' + nums.every(function (x) { return x < 5; }));
p(nums.find(function (x) { return x < 3; }) + ' ' + nums.findIndex(function (x) { return x === 4; }));
p(nums.findLast(function (x) { return x > 3; }) + ' ' + nums.findLastIndex(function (x) { return x > 9; }));

var seen = [];
nums.forEach(function (x, i, arr) {
  seen.push(i + ':' + x + ':' + (arr === nums));
});
p(seen.join(' '));

// Sorting: default order is by string, a comparator sorts numbers.
p(nums.slice().sort().join());
p([10, 9, 1, 100, 25].sort().join());
p([10, 9, 1, 100, 25].sort(function (a, b) { return a - b; }).join());
p(['pear', 'Apple', 'fig', undefined, 'apple'].sort().join());

// Stable: equal keys keep their order.
var people = [
  { name: 'ann', age: 30 },
  { name: 'bob', age: 25 },
  { name: 'cat', age: 30 },
  { name: 'dan', age: 25 },
  { name: 'eve', age: 35 },
];
p(people.sort(function (a, b) { return a.age - b.age; }).map(function (x) { return x.name; }).join());

// Holes.
var holes = [3, , 1, , 2];
var visits = 0;
holes.forEach(function () { visits++; });
p(visits + ' ' + holes.map(function (x) { return x * 2; }).join());
holes.sort();
p(holes.join() + ' ' + holes.length + ' ' + (3 in holes));

// Errors.
try {
  [].reduce(function (a, b) { return a + b; });
} catch (e) {
  p(e.name);
}
try {
  [1, 2].map('not a function');
} catch (e) {
  p(e.name);
}

// Chaining.
p([1, 2, 3, 4, 5, 6]
  .filter(function (x) { return x % 2 === 0; })
  .map(function (x) { return x * x; })
  .reduce(function (a, b) { return a + b; }, 0));
