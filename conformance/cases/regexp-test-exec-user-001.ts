// A RegExp given an own `exec` under a computed key: typed `test`
// reaches it through RegExpExec (§22.2.6.16, §22.2.7.1) and typed
// `exec` reads it, so the user function decides; `lastIndex` of a
// global RegExp moves only if that function moves it.
let n = 0;
const re = /c/g;
const k = "exec";
(re as any)[k] = function (s: string): any {
  n++;
  return null;
};
console.log(re.test("abc"), n, re.lastIndex);
console.log(re.exec("abc"), n, re.lastIndex);
const re2 = /zz/;
const key = ["ex", "ec"].join("");
(re2 as any)[key] = function (s: string): any {
  n++;
  return { index: 7, seen: s };
};
console.log(re2.test("abc"), n);
const m: any = re2.exec("abc");
console.log(m.index, m.seen, n);
function t(r: RegExp, s: string): boolean {
  return r.test(s);
}
console.log(t(re, "c"), t(/c/, "c"), t(/c/, "x"), n);
const plain = /b/g;
console.log(plain.test("abc"), plain.lastIndex, plain.exec("abcb")?.index, plain.lastIndex);
