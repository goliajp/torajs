// Calls in tail position that hand more stack arguments than they
// were given, of numbers that are not integers (the floating-point
// argument registers run out first) and of strings and numbers mixed,
// 200k rounds deep; and a function that releases its own stack
// arguments entered through a function value, from a non-tail call
// and from a tail call through that value.
const DEPTH = 200001;

function fnarrow(
  n: number, a: number, b: number, c: number, d: number, e: number,
  f: number, g: number, h: number, i: number,
): number {
  if (n === 0) return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f + 7 * g + 8 * h + 9 * i;
  return fwide(n - 1, b, a, c, d, e, f, g, h, i, 0.25, 0.125);
}

function fwide(
  n: number, a: number, b: number, c: number, d: number, e: number,
  f: number, g: number, h: number, i: number, j: number, k: number,
): number {
  if (n === 0) return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f + 7 * g + 8 * h + 9 * i + 10 * j + 11 * k;
  return fnarrow(n - 1, a + j, b, c, d, e, f, g, i, h + k);
}

console.log(fnarrow(DEPTH, 0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5));
console.log(fwide(DEPTH, 0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, 10.5));

function mnarrow(
  n: number, a: string, x: number, b: string, y: number, c: string, z: number,
  d: string, w: number, e: string, v: number, f: string, u: number,
  g: string, t: number, h: string, s: number, i: string, r: number,
): string {
  if (n === 0) return [a, b, c, d, e, f, g, h, i].join("") + ":" + (x + y + z + w + v + u + t + s + r);
  return mwide(n - 1, i, r, a, x, b, y, c, z, d, w, e, v, f, u, g, t, h, s, "j", 0.75);
}

function mwide(
  n: number, a: string, x: number, b: string, y: number, c: string, z: number,
  d: string, w: number, e: string, v: number, f: string, u: number,
  g: string, t: number, h: string, s: number, i: string, r: number,
  j: string, q: number,
): string {
  if (n === 0) return [a, b, c, d, e, f, g, h, i, j].join("") + ":" + (x + y + z + w + v + u + t + s + r + q);
  return mnarrow(n - 1, j, q, a, x, b, y, c, z, d, w, e, v, f, u, g, t, h, s + r);
}

console.log(mnarrow(DEPTH, "a", 0.5, "b", 1.5, "c", 2.5, "d", 3.5, "e", 4.5, "f", 5.5, "g", 6.5, "h", 7.5, "i", 8.5));

function snarrow(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string,
): string {
  if (n === 0) return "snarrow:" + a + b + c + d + e + f + g + h + i;
  return swide(n - 1, i, a, b, c, d, e, f, g, h, "j", "k");
}

function swide(
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string, j: string, k: string,
): string {
  if (n === 0) return "swide:" + a + b + c + d + e + f + g + h + i + j + k;
  return snarrow(n - 1, k, a, b, c, d, e, f, g, j);
}

type Wide = (
  n: number, a: string, b: string, c: string, d: string, e: string,
  f: string, g: string, h: string, i: string, j: string, k: string
) => string;
const held: Wide[] = [swide];
function viaValue(n: number, tag: string): string {
  const w = held[n % 1];
  return tag + w(n, "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k").length;
}
function tailViaValue(n: number): string {
  const w = held[0];
  return w(n, "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11");
}
console.log(viaValue(DEPTH, "value:"), viaValue(3, "short:"));
console.log(tailViaValue(DEPTH), tailViaValue(DEPTH + 1));
console.log(snarrow(DEPTH, "a", "b", "c", "d", "e", "f", "g", "h", "i"));
