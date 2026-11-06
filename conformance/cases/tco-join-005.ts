// Strict tail calls of `any` closures taking seven and eight
// parameters, one with a default: each passes its own parameters on,
// rotated, 200k rounds deep, entered through its binding, never by a
// direct call.
const DEPTH = 200000;

let seven: any = function (n: any, a: any, b: any, c: any, d: any, e: any, f: any): any {
  if (n === 0) return [a, b, c, d, e, f].join("");
  return seven(n - 1, f, a, b, c, d, e);
};
console.log(seven(DEPTH, "a", "b", "c", "d", "e", "f"));

let eight: any = function (
  n: any, a: any, b: any, c: any, d: any, e: any, f: any, g: any = "g",
): any {
  if (n === 0) return [a, b, c, d, e, f, g].join("");
  return eight(n - 1, g, a, b, c, d, e, f);
};
console.log(eight(DEPTH, "a", "b", "c", "d", "e", "f"), eight(DEPTH + 1, 1, 2, 3, 4, 5, 6, 7));
