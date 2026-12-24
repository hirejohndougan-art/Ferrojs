// Async functions and await (task 1.12g): what runs when, and how
// results and errors travel.
async function fetchValue(name, value) {
  print('start ' + name);
  const got = await value;
  print('resumed ' + name + ' with ' + got);
  return name + ':' + got;
}

const first = fetchValue('a', 1);
const second = fetchValue('b', Promise.resolve(2));
print('both started');
first.then((v) => print('first ' + v));
second.then((v) => print('second ' + v));

async function failing() {
  await null;
  throw new TypeError('nope');
}
failing().catch((e) => print('caught ' + e.constructor.name + ' ' + e.message));

async function recovering() {
  try {
    await Promise.reject(new RangeError('bad'));
  } catch (e) {
    print('recovered from ' + e.message);
    return 'ok';
  } finally {
    print('finally runs');
  }
}
recovering().then((v) => print('recovering ' + v));

const sum = async (n) => {
  let total = 0;
  for (let i = 1; i <= n; i++) total += await i;
  return total;
};
sum(4).then((v) => print('sum ' + v));

const thenable = { then(resolve) { print('then called'); resolve('from thenable'); } };
(async () => print(await thenable))();

Promise.resolve().then(() => print('plain job'));
print('script end');
