// Labeled statements, break/continue through finally blocks, and how
// finally overrides completions (ECMA-262 14.13, 14.15). Written without
// array literals so it runs before task 1.12b.

// A labeled block can be left with break.
let out = '';
block: {
  out += 'a';
  if (out.length) break block;
  out += 'never';
}
out += 'b';
print(out);

// Nested labels on loops.
out = '';
outer: for (let i = 0; i < 4; i++) {
  inner: for (let j = 0; j < 4; j++) {
    if (j === i) continue outer;
    if (i === 3) break inner;
    out += i + '' + j + ',';
  }
  out += 'end' + i + ',';
}
print(out);

// break and continue run finally blocks on the way out.
out = '';
for (let i = 0; i < 3; i++) {
  try {
    if (i === 1) continue;
    if (i === 2) break;
    out += 'body' + i + ',';
  } finally {
    out += 'fin' + i + ',';
  }
}
print(out);

// Labeled break through two finally blocks, innermost first.
out = '';
lbl: {
  try {
    try {
      out += 'in,';
      break lbl;
    } finally {
      out += 'f1,';
    }
  } finally {
    out += 'f2,';
  }
}
out += 'after';
print(out);

// A return in finally overrides a return, a throw and a break.
function overrideReturn() {
  try {
    return 'try';
  } finally {
    return 'finally';
  }
}
function overrideThrow() {
  try {
    throw new Error('lost');
  } finally {
    return 'swallowed';
  }
}
function overrideBreak() {
  for (;;) {
    try {
      break;
    } finally {
      return 'from finally';
    }
  }
  return 'after loop';
}
print(overrideReturn() + '|' + overrideThrow() + '|' + overrideBreak());

// break in finally discards a pending throw.
function breakDiscardsThrow() {
  let n = 0;
  while (true) {
    try {
      n++;
      throw new TypeError('x');
    } finally {
      break;
    }
  }
  return 'ok ' + n;
}
print(breakDiscardsThrow());

// continue in finally discards a pending return.
function continueDiscardsReturn() {
  let n = 0;
  for (let i = 0; i < 3; i++) {
    try {
      return 'early';
    } finally {
      n++;
      continue;
    }
  }
  return 'late ' + n;
}
print(continueDiscardsReturn());

// The try's return value is computed before finally runs.
function evalBeforeFinally() {
  let x = 1;
  try {
    return x;
  } finally {
    x = 2;
  }
}
print(evalBeforeFinally());

// finally runs once even when catch throws again.
out = '';
try {
  try {
    throw 1;
  } catch (e) {
    out += 'catch' + e + ',';
    throw e + 1;
  } finally {
    out += 'fin,';
  }
} catch (e2) {
  out += 'outer' + e2;
}
print(out);

// A throw from finally replaces the original exception.
try {
  try {
    throw new RangeError('first');
  } finally {
    throw new SyntaxError('second');
  }
} catch (e) {
  print(e.name);
}

// continue with a label through a finally inside a nested loop.
out = '';
loop: for (let i = 0; i < 3; i++) {
  for (let j = 0; j < 3; j++) {
    try {
      if (j === 1) continue loop;
      out += i + ':' + j + ' ';
    } finally {
      out += 'f ';
    }
  }
}
print(out);

// A loop whose body throws and is caught keeps counting.
let count = 0;
for (let i = 0; i < 5; i++) {
  try {
    if (i % 2) throw i;
    count += 10;
  } catch (e) {
    count += e;
  }
}
print(count);

// Labeled while and do-while with continue.
out = '';
let w = 0;
again: while (w < 6) {
  w++;
  let d = 0;
  do {
    d++;
    if (w % 2 === 0) continue again;
  } while (d < 2);
  out += w + '' + d + ' ';
}
print(out);

// try/finally inside a function called from a loop that breaks.
let calls = 0;
function guarded(i) {
  try {
    if (i === 2) throw new Error('stop');
    return i;
  } finally {
    calls++;
  }
}
let total = 0;
for (let i = 0; i < 5; i++) {
  try {
    total += guarded(i);
  } catch (e) {
    break;
  }
}
print(total + ' ' + calls);
