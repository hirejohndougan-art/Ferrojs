// How many jobs each kind of await and return costs (Await, the 2019
// await optimisation, and resolving an async function's promise with a
// thenable). Each probe prints when it finishes; a ticker numbers the jobs.
let tick = 0;
function ticker(n) {
  if (n === 0) return;
  Promise.resolve().then(() => {
    tick++;
    ticker(n - 1);
  });
}
ticker(12);
const done = (name) => () => print(name + ' @' + tick);

// await of a native promise: one job.
(async () => { await Promise.resolve(); })().then(done('await native'));
// await of a non-promise value: one job too.
(async () => { await 7; })().then(done('await value'));
// await of a thenable: a job to call `then`, then one to resume.
(async () => { await { then(r) { r(); } }; })().then(done('await thenable'));
// await of a pending promise resolved later.
let release;
const gate = new Promise((r) => { release = r; });
(async () => { await gate; })().then(done('await gate'));
Promise.resolve().then(() => release());
// await of an async call: that call's own jobs come first.
async function inner() { await null; return 'in'; }
(async () => { await inner(); })().then(done('await inner'));
// Returning a promise from an async function: NewPromiseResolveThenableJob.
(async () => Promise.resolve())().then(done('return native'));
(async () => ({ then(r) { r(); } }))().then(done('return thenable'));
(async () => inner())().then(done('return inner'));
// Two awaits in sequence.
(async () => { await 1; await 2; })().then(done('await twice'));
// An already-rejected promise awaited inside try.
(async () => {
  try {
    await Promise.reject(new Error('x'));
  } catch (e) {
    return e.message;
  }
})().then(done('await rejected'));
// new Promise resolved with a native promise vs Promise.resolve of one.
const base = Promise.resolve();
new Promise((r) => r(base)).then(done('new Promise(r(p))'));
Promise.resolve(base).then(done('Promise.resolve(p)'));
print('sync end @' + tick);
