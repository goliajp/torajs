// Functions taking six `any` parameters keep every argument in a
// register, and their tail calls still run in constant stack.

function ping(n: any, a: any, b: any, c: any, d: any, e: any): any {
  if (n === 0) return a + b + c + d + e;
  return pong(n - 1, b, c, d, e, a);
}
function pong(n: any, a: any, b: any, c: any, d: any, e: any): any {
  if (n === 0) return "" + a + b + c + d + e;
  return ping(n - 1, e, a, b, c, d);
}
console.log(ping(1000000, 1, 2, 3, 4, 5));
console.log(ping(1000001, 1, 2, 3, 4, 5));
console.log(ping(7, "a", "b", "c", "d", "e"));

// the same through a closure that captures a counter
let rounds = 0;
const spin = (n: any, a: any, b: any): any => {
  rounds++;
  if (n === 0) return a + b;
  return spinBack(n - 1, b, a);
};
function spinBack(n: any, a: any, b: any): any {
  return spin(n, a, b);
}
console.log(spin(9, "x", "y"), rounds);
