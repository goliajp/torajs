// A function whose ninth string parameter arrives on the stack still
// leaves through the callee for a call in tail position: the entry
// copied the parameter to its own home, and the caller's slot it came
// from outlives the call.

function nine(a: string, b: string, c: string, d: string, e: string, f: string, g: string, h: string, i: string): string {
  return join(i, a);
}
function join(x: string, y: string): string {
  return x + "|" + y;
}
console.log(nine("a", "b", "c", "d", "e", "f", "g", "h", "i"));

// the ninth parameter is read after the call's other arguments moved
function shift(a: string, b: string, c: string, d: string, e: string, f: string, g: string, h: string, i: string): string {
  return join8(i, a, b, c, d, e, f, g);
}
function join8(a: string, b: string, c: string, d: string, e: string, f: string, g: string, h: string): string {
  return a + b + c + d + e + f + g + h;
}
console.log(shift("1", "2", "3", "4", "5", "6", "7", "8", "9"));

// object parameters on the stack: the callee reads the ninth's field
type Box = { v: number };
function boxes(a: Box, b: Box, c: Box, d: Box, e: Box, f: Box, g: Box, h: Box, i: Box): number {
  return weigh(i, a);
}
function weigh(x: Box, y: Box): number {
  return x.v * 100 + y.v;
}
const bx = (v: number): Box => ({ v });
console.log(boxes(bx(1), bx(2), bx(3), bx(4), bx(5), bx(6), bx(7), bx(8), bx(9)));

// a round trip through a two-argument helper: every round enters
// `rotate` (its own ninth parameter on the stack) and calls `hop`,
// whose call back into `rotate` passes a stack argument and so keeps
// its frame. The rounds stay shallow enough for those frames.
function rotate(a: string, b: string, c: string, d: string, e: string, f: string, g: string, h: string, i: string, n: number): string {
  if (n === 0) return a + b + c + d + e + f + g + h + i;
  return hop(n - 1, i, a);
}
function hop(n: number, x: string, y: string): string {
  return rotate(x, y, "c", "d", "e", "f", "g", "h", y + x.length, n);
}
console.log(rotate("a", "b", "c", "d", "e", "f", "g", "h", "i", 5000).length);
console.log(rotate("a", "b", "c", "d", "e", "f", "g", "h", "i", 3));
