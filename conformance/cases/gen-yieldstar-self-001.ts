// A generator that delegates to itself with `yield*` (§27.5.3.2).

function* countdown(n) {
  if (n > 0) yield* countdown(n - 1);
  return 1;
}
console.log(countdown(1).next().done);

function* cd(n: number): Generator<number> {
  if (n > 0) {
    yield n;
    yield* cd(n - 1);
  }
}
const seen: number[] = [];
for (const v of cd(3)) seen.push(v);
console.log(seen.join(","));

let sum = 0;
for (const v of cd(4)) sum += v;
console.log(sum);

function* twice(n: number): Generator<number> {
  if (n > 0) {
    yield n;
    yield* twice(n - 1);
    yield* twice(n - 1);
  }
}
console.log([...twice(3)].join(","));
