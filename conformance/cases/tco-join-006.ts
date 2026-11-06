// Strict tail calls between `any` closures of different parameter
// counts (seven and eight, six and seven), 200k rounds deep: each
// passes its own parameters on, rotated, and the wider callee gets
// one more argument, a short string literal, a long one or a number.
const DEPTH = 200000;
const LONG = "a string literal too long to box inline";

let seven: any = function (n: any, a: any, b: any, c: any, d: any, e: any, f: any): any {
  if (n === 0) return "7:" + [a, b, c, d, e, f].join("");
  return eight(n - 1, f, a, b, c, d, e, "g");
};
let eight: any = function (n: any, a: any, b: any, c: any, d: any, e: any, f: any, g: any): any {
  if (n === 0) return "8:" + [a, b, c, d, e, f, g].join("");
  return seven(n - 1, g, a, b, c, d, e);
};
console.log(seven(DEPTH, "a", "b", "c", "d", "e", "f"), seven(DEPTH + 1, "a", "b", "c", "d", "e", "f"));

let sevenL: any = function (n: any, a: any, b: any, c: any, d: any, e: any, f: any): any {
  if (n === 0) return [a, b, c, d, e, f].join("|").length;
  return eightL(n - 1, f, a, b, c, d, e, "a string literal too long to box inline");
};
let eightL: any = function (n: any, a: any, b: any, c: any, d: any, e: any, f: any, g: any): any {
  if (n === 0) return [a, b, c, d, e, f, g].join("|") === [a, b, c, d, e, f, LONG].join("|");
  return sevenL(n - 1, g, a, b, c, d, e);
};
console.log(sevenL(DEPTH, 1, 2, 3, 4, 5, 6), eightL(DEPTH + 1, 1, 2, 3, 4, 5, 6, 7));

let six: any = function (n: any, a: any, b: any, c: any, d: any, e: any): any {
  if (n === 0) return "6:" + [a, b, c, d, e].join("");
  return sevenN(n - 1, e, a, b, c, d, 6);
};
let sevenN: any = function (n: any, a: any, b: any, c: any, d: any, e: any, f: any): any {
  if (n === 0) return "7:" + [a, b, c, d, e, f].join("");
  return n > 0 && six(n - 1, f, a, b, c, d);
};
console.log(six(DEPTH, "a", "b", "c", "d", "e"), six(DEPTH + 1, "a", "b", "c", "d", "e"));
