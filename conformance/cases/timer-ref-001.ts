// ref() / unref() / hasRef() / close(): an unreferenced timer does not
// hold the process open, and the four that answer the timer answer it
const t = setTimeout(() => console.log("t fires, referenced again"), 5);
console.log("fresh", t.hasRef());
console.log("unref answers t", t.unref() === t, t.hasRef());
t.unref();
console.log("unref twice", t.hasRef());
console.log("ref answers t", t.ref() === t, t.hasRef());

const u = setTimeout(() => console.log("u: never, unreferenced and nothing else waits"), 200);
u.unref();

const c = setTimeout(() => console.log("c: never, closed"), 1);
console.log("close answers c", c.close() === c, c.hasRef());
c.ref();
console.log("ref after close", c.hasRef());

const iv = setInterval(() => console.log("iv: never runs past the last referenced timer"), 50);
iv.unref();

const k = setTimeout(() => {
  console.log("k in its callback", k.hasRef());
  setTimeout(() => console.log("k after it fired", k.hasRef()), 1);
}, 10);
