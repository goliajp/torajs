// A `yield*` entered again on each turn of a loop (§27.5.3.2).

function* inner(k) {
  yield k;
  yield k + 1;
}
function* outer() {
  for (var i = 0; i < 3; i++) {
    yield* inner(i * 10);
  }
}
console.log([...outer()].join(","));
