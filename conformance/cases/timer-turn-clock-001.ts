// a turn that begins with no timer armed still runs the timer one of its
// immediates arms, directly or from a microtask, once that timer is due
// by the time the turn's immediates are done; a timer a timer callback
// arms waits for the next turn
function spin(ms: number) {
  const end = Date.now() + ms;
  while (Date.now() < end) {}
}
const order: string[] = [];
let k = 0;
function step() {
  k++;
  order.push("i" + k);
  if (k === 3) {
    setTimeout(() => order.push("t1"), 1);
    spin(3);
  }
  if (k === 6) {
    Promise.resolve().then(() => {
      setTimeout(() => order.push("t2"), 1);
      spin(3);
    });
  }
  if (k < 8) {
    setImmediate(step);
  } else {
    setTimeout(() => {
      order.push("a");
      setTimeout(() => order.push("x"), 1);
      spin(3);
    }, 2);
    setTimeout(() => order.push("b"), 2);
    setTimeout(() => console.log(order.join(",")), 40);
  }
}
setImmediate(step);
