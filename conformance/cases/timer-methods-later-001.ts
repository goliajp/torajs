// the timer methods answer on every timer, not only the first one set
const a = setTimeout(() => console.log("a"), 1);
console.log(a.hasRef());
a.unref();
console.log(a.hasRef());
a.ref();
const b = setTimeout(() => console.log("b"), 2);
console.log(b.hasRef(), a.hasRef());
const c = setImmediate(() => console.log("c"));
console.log(c.hasRef());
c.unref();
console.log(c.hasRef());
c.ref();
const d = setInterval(() => {
  console.log("d");
  clearInterval(d);
}, 3);
console.log(d.hasRef());
const e = setTimeout(() => console.log("never"), 100000);
e.unref();
console.log(e.hasRef());
