// setInterval re-arms after each run until clearInterval, which its
// own callback may call.

let n = 0;
const iv = setInterval(() => {
  n++;
  console.log("tick", n);
  if (n === 3) clearInterval(iv);
}, 2);

let m = 0;
const other = setInterval(() => {
  m++;
}, 1);
setTimeout(() => {
  clearInterval(other);
  console.log("stopped other at least twice:", m >= 2);
}, 30);
