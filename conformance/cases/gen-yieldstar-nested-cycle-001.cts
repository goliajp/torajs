// Two generators that delegate to each other with `yield*`, one nested
// in the other (§27.5.3.2).

function* a(n) {
  function* b(m) {
    yield "b" + m;
    if (m > 0) yield* a(m - 1);
  }
  yield "a" + n;
  if (n > 0) yield* b(n - 1);
}
console.log([...a(3)].join(","));
