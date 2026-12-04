// RegExpExec (§22.2.7.1) over an own `exec`: a callable one must
// answer an Object or null, else TypeError; a non-callable one is
// passed over for the builtin matcher, while `re.exec(s)` calls the
// property it reads and throws.
const k = "exec";
const re = /c/;
(re as any)[k] = function (): any {
  return 5;
};
try {
  console.log(re.test("abc"));
} catch (e) {
  console.log("number result threw", e instanceof TypeError);
}
const re1 = /c/;
(re1 as any)[k] = function (): any {
  return undefined;
};
try {
  console.log(re1.test("abc"));
} catch (e) {
  console.log("undefined result threw", e instanceof TypeError);
}
const re2 = /c/g;
(re2 as any)[k] = 5;
console.log(re2.test("abc"), re2.lastIndex, re2.test("abc"), re2.lastIndex);
try {
  re2.exec("abc");
  console.log("no throw");
} catch (e) {
  console.log("exec call threw", e instanceof TypeError);
}
const re3 = /c/;
(re3 as any)[k] = function (): any {
  throw new RangeError("from exec");
};
try {
  re3.test("abc");
} catch (e) {
  console.log("exec throw passes", e instanceof RangeError);
}
