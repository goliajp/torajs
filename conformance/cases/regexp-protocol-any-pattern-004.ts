// A computed-key write gives a RegExp an own `exec` through one `any`
// binding, and the String methods reach the same RegExp through
// another: RegExpExec (§22.2.7.1) calls the own `exec`, so nothing
// matches, while a RegExp the write did not reach still matches.
const re0 = /b/;
const h: any = re0;
const k = ["ex", "ec"].join("");
h[k] = function (s: string) {
  return null;
};
const re: any = re0;
console.log("abc".replace(re, "Y"), "abc".search(re), "abc".match(re));
function f(p: any) {
  return "abc".replace(p, "Y") + " " + "abc".search(p);
}
console.log(f(re0));
const plain: any = /c/;
console.log("abc".replace(plain, "Z"), "abc".search(plain), f(/a/));
