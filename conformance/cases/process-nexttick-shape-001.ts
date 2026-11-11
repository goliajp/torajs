// the callback shapes of process.nextTick: one written in place, a
// named function and a const arrow that take nothing, one whose
// parameters stay undefined, arguments of another type than the
// parameter's, and a name bound twice
let order: string[] = [];
function named(): void {
  order.push("named");
}
const arrow = (): number => order.push("arrow");
function maybe(a?: number, b?: string): void {
  console.log("maybe", a, b);
}
function show(n: number): void {
  console.log("show", n, typeof n);
}
function twice(): void {
  console.log("outer twice");
}
{
  const twice = (tag: string): void => console.log("inner twice", tag);
  process.nextTick(twice, "x");
}
process.nextTick(() => order.push("inline"));
process.nextTick(named);
process.nextTick(arrow);
process.nextTick(maybe);
process.nextTick(maybe, 7);
process.nextTick(show, "text");
process.nextTick(twice);
process.nextTick(function (this: any): void {
  console.log("function expression", order.join(","));
});
console.log("sync");
