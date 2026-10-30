let f = Function("a", "b", "return a + b");
const show = function (fn) {
  const text = "" + fn;
  console.log(typeof fn, fn(2, 3), fn.length, text.startsWith("function "));
};
show(f);
function viaAny(fn: any): string {
  return typeof fn + " " + fn(4, 5);
}
console.log(viaAny(f));
let g = Function("return 7");
const keep: any[] = [g];
console.log(keep[0](), keep[0] === g);
