// The arguments after the delay go to the callback; a named function
// is a callback like an arrow; a callback that is not callable throws a
// TypeError at the call.

setTimeout((a: number, b: string, c: any) => console.log("args", a, b, c), 0, 1, "two");

function named(x: number) {
  console.log("named", x * 2);
}
setTimeout(named, 0, 21);

let count = 0;
const iv = setInterval(
  (step: number) => {
    count += step;
    console.log("count", count);
    if (count >= 30) clearInterval(iv);
  },
  1,
  10,
);

const t = setTimeout(() => {}, 0);
console.log(typeof t);

for (const bad of [5, "console.log(1)", undefined, null, {}]) {
  try {
    setTimeout(bad as any, 0);
    console.log("no throw");
  } catch (e: any) {
    console.log(e instanceof TypeError, e.message);
  }
}
try {
  setInterval(42 as any, 0);
} catch (e: any) {
  console.log(e instanceof TypeError, e.message);
}
console.log("sync");
