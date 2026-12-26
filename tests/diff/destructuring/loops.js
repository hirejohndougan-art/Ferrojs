// Patterns in for-of and for-in heads: declarations and assignment
// patterns (ECMAScript 14.7.5, ForIn/OfBodyEvaluation).
function show(...a) {
  let s = '';
  for (let i = 0; i < a.length; i++) s += (i ? ' ' : '') + String(a[i]);
  print(s);
}
// for-of with declaration patterns.
{
  const pairs = [
    [1, 'one'],
    [2, 'two'],
  ];
  let out = '';
  for (const [n, name] of pairs) out += n + name + ';';
  for (let { length } of ['ab', 'cde']) out += length + ';';
  show(out);
}

// Each iteration gets fresh let bindings from the pattern.
{
  const fns = [];
  for (const [i] of [[0], [1], [2]]) fns.push(() => i);
  show(fns.map((f) => f()).join(','));
}

// for-in with a pattern destructures the key string.
{
  let out = '';
  for (const [first, ...others] in { abc: 1, de: 2 }) out += first + others.length + ';';
  for (var { length: len } in { four: 1 }) out += len + ';';
  show(out);
}

// Assignment-pattern heads.
{
  let out = '';
  let k, v;
  for ([k, v] of [['x', 9], ['y', 8]]) out += k + v + ';';
  const target = {};
  for ({ a: target.a, b: target.b = 'dflt' } of [{ a: 'A' }, { a: 'B', b: 'b' }]) out += target.a + target.b + ';';
  let first, rest;
  for ([first, ...rest] of ['abc', 'de']) out += first + rest.length + ';';
  let len;
  for ({ length: len } in { four: 1, sixsix: 2 }) out += len + ';';
  show(out);

  // The iterator of each element is closed when the pattern is short.
  let closes = 0;
  const closing = function () {
    return {
      [Symbol.iterator]() {
        return {
          next() {
            return { value: 1, done: false };
          },
          return() {
            closes++;
            return {};
          },
        };
      },
    };
  };
  let one;
  for ([one] of [closing(), closing()]);
  show(one, closes);

  // An error in the pattern closes the outer iterator too.
  let outerClosed = 0;
  const outer = {
    [Symbol.iterator]() {
      return {
        next() {
          return { value: null, done: false };
        },
        return() {
          outerClosed++;
          return {};
        },
      };
    },
  };
  try {
    for ({ x: k } of outer);
  } catch (e) {
    show(e instanceof TypeError, outerClosed);
  }
}
