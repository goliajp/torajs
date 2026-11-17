// setInterval re-arms after each run until clearInterval, which its
// own callback may call. The second interval is stopped only once it
// has run twice, so the order of the output does not depend on how
// late the timers fire.

let n = 0;
let m = 0;
const other = setInterval(() => {
  m++;
}, 1);

const iv = setInterval(() => {
  n++;
  console.log("tick", n);
  if (n === 3) {
    clearInterval(iv);
    const stop = () => {
      if (m < 2) {
        setTimeout(stop, 1);
        return;
      }
      clearInterval(other);
      console.log("stopped other at least twice:", m >= 2);
    };
    setTimeout(stop, 1);
  }
}, 2);
