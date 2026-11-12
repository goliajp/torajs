// a binding initialized from a branch both of whose arms read a
// namespace static is called like the plain alias
const c = process.argv.length > 99;
const g = c ? Math.max : Math.min;
console.log(g(3, 1, 2));
const h = !c ? Math.max : Math.min;
console.log(h(3, 1, 2));
const k = c ? Math.floor : c ? Math.round : Math.ceil;
console.log(k(1.2));
function inner(): void {
  const s = c ? Math.sqrt : Math.cbrt;
  console.log(s(27));
}
inner();
let m = c ? Math.max : Math.min;
console.log(m(9, 4));
m = Math.max;
console.log(m(9, 4));
