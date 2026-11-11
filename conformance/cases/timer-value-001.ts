// the timer globals read as values are callable functions that do what
// a direct call does
const st = setTimeout;
const si = setInterval;
const ct = clearTimeout;
const ci = clearInterval;
console.log(typeof st, typeof si, typeof ct, typeof ci);
console.log(st === setTimeout, ct === clearTimeout, st === si);

const fns: any[] = [st, si];
st(() => console.log("st ran", 1), 1);
const never = st(() => console.log("never"), 1);
ct(never);
console.log(ct(never), clearTimeout(never), ci(never));
let n = 0;
const iv = si(() => {
  n++;
  console.log("si tick", n);
  if (n === 2) ci(iv);
}, 2);
fns[0]((a: number, b: string) => console.log("through an array", a, b), 30, 7, "x");

function later(schedule: any, label: string) {
  schedule(() => console.log("passed as an argument:", label), 40);
}
later(setTimeout, "setTimeout");

const g = globalThis.setTimeout;
g(() => console.log("globalThis.setTimeout read"), 50);
globalThis.setTimeout(() => console.log("globalThis.setTimeout call"), 60);
