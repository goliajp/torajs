// A generator that delegates to itself with `yield*`, in a sloppy
// script and in a strict function (§27.5.3.2).

function* countdown(n) {
  if (n > 0) yield* countdown(n - 1);
  return 1;
}
console.log(countdown(1).next().done);

function* cd(n) {
  if (n > 0) {
    yield n;
    yield* cd(n - 1);
  }
  return 0;
}
var r = [];
for (var v of cd(3)) r.push(v);
console.log(r.join(","));

function strictRun() {
  "use strict";
  function* down(n) {
    if (n > 0) {
      yield n;
      yield* down(n - 1);
    }
  }
  return [...down(3)].join(",");
}
console.log(strictRun());
