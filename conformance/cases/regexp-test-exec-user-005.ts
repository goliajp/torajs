// An own `exec` written on a RegExp held in an `any` binding, by a
// spelled and by a computed key, in a program that also writes a
// string dictionary under computed keys: typed and any `test` /
// `exec` both reach the user function (§22.2.6.16, §22.2.7.1).
const d: { [k: string]: string | undefined } = {};
d[["ke", "y"].join("")] = "v";
let n = 0;
const re = /c/g;
const a: any = re;
a["exec"] = function (s: string): any {
  n++;
  return null;
};
console.log(re.test("abc"), n, re.lastIndex);
console.log(re.exec("abc"), n, re.lastIndex);
console.log(a.test("abc"), n);
console.log(a.exec("abc"), n);
const re2 = /zz/;
const b: any = re2;
b[["ex", "ec"].join("")] = function (s: string): any {
  n++;
  return { index: 3, seen: s };
};
console.log(re2.test("abc"), n);
const m: any = re2.exec("abc");
console.log(m.index, m.seen, n);
console.log(b.test("q"), b.exec("q").seen, n);
console.log(/c/.test("abc"), d["key"]);
