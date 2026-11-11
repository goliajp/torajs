// refresh() re-arms a timer a whole delay from now, from outside its
// callback or inside it; a cleared timer stays cleared
const a = setTimeout(() => console.log("a: refreshed at 30, runs at 90, after b"), 60);
const b = setTimeout(() => console.log("b: runs at 70"), 70);
setTimeout(() => console.log("refresh answers a", a.refresh() === a), 30);

let n = 0;
const r = setTimeout(() => {
  n++;
  console.log("r fired", n, r.hasRef());
  if (n < 3) r.refresh();
}, 120);

const c = setTimeout(() => console.log("c: never, cleared"), 1);
clearTimeout(c);
c.refresh();
console.log("cleared then refreshed", c.hasRef());

let m = 0;
const iv = setInterval(() => {
  m++;
  console.log("iv tick", m);
  if (m === 2) {
    clearInterval(iv);
    iv.refresh();
  }
}, 200);
