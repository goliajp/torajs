// Calls in tail position that pass more strings than the argument
// registers hold, so some travel on the stack, 200k rounds deep: a
// function rotating its own parameters into itself, two functions
// handing them back and forth, and one with eleven strings ending in
// a callee that takes ten.
const DEPTH = 200003;

function spin(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string, j: string,
): string {
  if (n === 0) return a + b + c + d + e + f + g + h + i + j;
  return spin(n - 1, j, a, b, c, d, e, f, g, h, i);
}
console.log(spin(DEPTH, "a", "b", "c", "d", "e", "f", "g", "h", "i", "j"));

function ping(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string, j: string,
): string {
  if (n === 0) return "ping:" + a + b + c + d + e + f + g + h + i + j;
  return pong(n - 1, b, a, c, d, e, f, g, h, i, j);
}

function pong(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string, j: string,
): string {
  if (n === 0) return "pong:" + a + b + c + d + e + f + g + h + i + j;
  return ping(n - 1, a, b, c, d, e, f, g, h, j, i);
}
console.log(ping(DEPTH, "a", "b", "c", "d", "e", "f", "g", "h", "i", "j"));

function narrow(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string, j: string,
): string {
  if (n === 0) return "narrow:" + a + b + c + d + e + f + g + h + i + j;
  return narrow(n - 1, b, c, d, e, f, g, h, i, j, a);
}

function wide(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string, j: string, k: string,
): string {
  if (n === 0) return narrow(DEPTH, k, a, b, c, d, e, f, g, h, i);
  return wide(n - 1, k, a, b, c, d, e, f, g, h, i, j);
}
console.log(wide(DEPTH, "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"));
