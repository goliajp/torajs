// `Object.defineProperty(C.prototype, Symbol.toStringTag, …)` with the
// global Symbol cannot define `exec`: Symbol.toStringTag is a symbol
// (§20.4.2.15), so typed `test` / `exec` keep the builtin matcher.
class Tagged {}
Object.defineProperty(Tagged.prototype, Symbol.toStringTag, { value: "Tagged", configurable: true });
Reflect.defineProperty(Tagged.prototype, Symbol.iterator, { value: undefined, configurable: true });
const re = /c/g;
console.log(re.test("abc"), re.lastIndex);
console.log(re.exec("abcc")?.index, re.lastIndex);
function t(r: RegExp, s: string): boolean {
  return r.test(s);
}
console.log(t(/a/, "a"), t(/a/, "b"), Object.prototype.toString.call(new Tagged()));
