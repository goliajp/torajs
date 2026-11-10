// clearTimeout / clearInterval disarm a pending timer; the two share
// one list, a timer that already ran is left alone, and anything that
// is not a timer is ignored.

const never = setTimeout(() => console.log("cleared timer ran"), 0);
clearTimeout(never);

const viaInterval = setTimeout(() => console.log("cleared via clearInterval ran"), 0);
clearInterval(viaInterval);

clearTimeout(undefined);
clearTimeout(null as any);
clearTimeout(123456 as any);
clearTimeout("x" as any);
clearTimeout({} as any);
clearTimeout();

let victim: any;
const first = setTimeout(() => {
  console.log("first");
  clearTimeout(victim);
  clearTimeout(first);
}, 5);
victim = setTimeout(() => console.log("victim ran"), 5);
setTimeout(() => {
  console.log("last");
  clearTimeout(first);
}, 10);
console.log("sync");
