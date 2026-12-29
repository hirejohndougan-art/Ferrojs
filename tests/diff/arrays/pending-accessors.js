// Accessor elements (an index with a getter or setter) are not built
// yet: defining one fails. Array methods read them in index order.
function p(x) {
  print(String(x));
}
var AP = Array.prototype;

// Getters on the array-like run in order.
var log = [];
var getters = { length: 3 };
['a', 'b', 'c'].forEach(function (v, i) {
  Object.defineProperty(getters, i, {
    get: function () {
      log.push(i);
      return v;
    },
  });
});
p(AP.join.call(getters) + ' ' + log.join());
log = [];
p(AP.lastIndexOf.call(getters, 'a') + ' ' + log.join());

// Accessor elements on a real array.
var arr = [1, 2, 3];
var hits = 0;
Object.defineProperty(arr, 1, {
  get: function () {
    hits++;
    return 'g';
  },
  configurable: true,
});
p(arr.join() + ' ' + arr.indexOf('g') + ' ' + arr.slice(1).join() + ' ' + hits);
var setLog = [];
Object.defineProperty(arr, 5, {
  set: function (v) {
    setLog.push(v);
  },
});
arr[5] = 'stored?';
p(arr.length + ' ' + arr[5] + ' ' + setLog.join());
