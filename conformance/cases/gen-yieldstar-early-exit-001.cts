// `return` / `throw` on a generator that delegates with `yield*`, before
// its first `next()` and while it sits in the delegate (§27.5.3.2).

function* inner() {
  yield 1;
  yield 2;
}
function* outer() {
  yield* inner();
  yield 3;
}

var a = outer();
console.log(JSON.stringify(a.return(7)), JSON.stringify(a.next()));

var b = outer();
try {
  b.throw(new Error("x"));
} catch (e) {
  console.log(e.message);
}
console.log(JSON.stringify(b.next()));

var c = outer();
c.next();
console.log(JSON.stringify(c.return(7)), JSON.stringify(c.next()));

var d = outer();
d.next();
try {
  d.throw(new Error("y"));
} catch (e) {
  console.log(e.message);
}
console.log(JSON.stringify(d.next()));
