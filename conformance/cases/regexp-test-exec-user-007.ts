// A local binding named Symbol is not the global one: its
// `toStringTag` here is the string "exec", so the defineProperty
// below gives RegExp.prototype an `exec` that typed and any `test` /
// `exec` reach through RegExpExec (§22.2.6.16, §22.2.7.1).
let n = 0;
function install(): void {
  const Symbol = { toStringTag: "exec" };
  Object.defineProperty(RegExp.prototype, Symbol.toStringTag, {
    value: function (s: string): any {
      n++;
      return s === "hit" ? ["hit"] : null;
    },
    configurable: true,
    writable: true,
  });
}
const re = /c/g;
console.log(re.test("abc"), n, re.lastIndex);
install();
console.log(re.test("abc"), n, re.lastIndex);
console.log(re.test("hit"), n);
console.log(re.exec("abc"), n);
const a: any = /z/;
console.log(a.test("abc"), a.test("hit"), n);
