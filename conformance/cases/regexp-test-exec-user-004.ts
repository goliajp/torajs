// A computed-key write into a string dictionary cannot land on a
// RegExp (a RegExp is not assignable to an index-signature type), so
// it does not stand typed `test` / `exec` down: they keep the builtin
// matcher, and a dictionary entry named `exec` stays the dictionary's.
const d: { [k: string]: string | undefined } = {};
const k = ["ex", "ec"].join("");
d[k] = "not a function";
d[["la", "st"].join("")] = "x";
const re = /c/g;
console.log(re.test("abc"), re.lastIndex);
console.log(re.exec("abcc")?.index, re.lastIndex);
const once = /b/;
console.log(once.test("abc"), once.exec("abc")?.index, once.test("xyz"));
function t(r: RegExp, s: string): boolean {
  return r.test(s);
}
console.log(t(/a/, "a"), t(/a/, "b"), d[k], d["last"], Object.keys(d).length);
