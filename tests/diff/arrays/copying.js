// The copying and searching methods: slice/splice argument clamping,
// concat and isConcatSpreadable, includes vs indexOf, at and fill.
function p(x) {
  print(String(x));
}

var a = [0, 1, 2, 3, 4, 5];
var args = [
  [],
  [2],
  [-2],
  [2, 4],
  [4, 2],
  [-4, -1],
  [-100, 100],
  [1.7, 3.2],
  ['1', '3'],
  [NaN, NaN],
  [undefined, undefined],
  [0, -0],
  [Infinity],
  [-Infinity, 2],
];
var out = [];
for (var i = 0; i < args.length; i++) out.push('[' + a.slice.apply(a, args[i]).join() + ']');
p('slice ' + out.join(' '));

out = [];
var sargs = [[1], [1, 2], [-2, 1], [1, 0, 'x', 'y'], [10, 1, 'z'], [-100, 2], [2, -1], [1, undefined], [undefined]];
for (var j = 0; j < sargs.length; j++) {
  var c = a.slice();
  var removed = c.splice.apply(c, sargs[j]);
  out.push(removed.join() + '/' + c.join());
}
p('splice ' + out.join(' | '));
var none = [1, 2];
p('splice no args ' + none.splice().length + ' ' + none.join());

// concat.
var arrLike = { length: 2, 0: 'x', 1: 'y' };
p([1].concat(arrLike).length + ' ' + [1].concat([2, [3]]).length);
arrLike[Symbol.isConcatSpreadable] = true;
p([1].concat(arrLike).join());
var notSpread = [7, 8];
notSpread[Symbol.isConcatSpreadable] = false;
p([1].concat(notSpread).length + ' ' + ([1].concat(notSpread)[1] === notSpread));
p([].concat('ab', 1, null, undefined, true).length);
var holey = [1];
holey.length = 3;
p([].concat(holey, holey).length + ' ' + (1 in [].concat(holey)));



// includes vs indexOf.
var odd = [NaN, -0, undefined, null, '1'];
p(odd.indexOf(NaN) + ' ' + odd.includes(NaN) + ' ' + odd.indexOf(0) + ' ' + odd.includes(0));
p(odd.indexOf(null) + ' ' + odd.indexOf(1) + ' ' + odd.includes('1') + ' ' + odd.includes());
p([1, 2, 3].includes(1, 1) + ' ' + [1, 2, 3].includes(3, -1) + ' ' + [1, 2, 3].includes(1, -100) + ' ' + [1, 2, 3].includes(3, 100));
p([1, 2, 1].lastIndexOf(1, -2) + ' ' + [1, 2, 1].lastIndexOf(1, -100) + ' ' + [1, 2, 1].lastIndexOf(1, 100) + ' ' + [1, 2, 1].lastIndexOf(1, undefined));
p([1, 2, 1].indexOf(1, '1') + ' ' + [1, 2, 1].indexOf(1, NaN) + ' ' + [1, 2, 1].indexOf(1, Infinity));

// at.
var at = [10, 20, 30];
p([at.at(), at.at(-0), at.at(1.9), at.at(-1.9), at.at('2'), at.at(NaN), at.at(-4), at.at(3)].join());

// fill argument clamping.
p([1, 2, 3, 4, 5].fill(0, -2).join() + ' ' + [1, 2, 3, 4, 5].fill(0, 1, 2).join() + ' ' + [1, 2, 3].fill(0, 5).join() + ' ' + [1, 2, 3].fill(0, NaN, NaN).join());
