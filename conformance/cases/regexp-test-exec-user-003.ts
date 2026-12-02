// `test` over an `any` receiver and through the reified
// `RegExp.prototype.test` value's `.call`: §22.2.6.16 asks only for an
// Object `this`, converts the argument with ToString, and calls
// whatever `exec` it finds.
let n = 0;
const ca: any = /c/g;
ca.exec = function (s: string) {
  n++;
  return typeof s === "string" && s === "123" ? [s] : null;
};
console.log(ca.test("abc"), n, ca.lastIndex);
console.log(ca.exec("abc"), n);
console.log(ca.test(123), n);
const plain: any = /c/;
console.log(plain.test("abc"), plain.test("xyz"), n);
const test: any = RegExp.prototype.test;
console.log(test.call(ca, "abc"), test.call(plain, "abc"), n);
const objNull: any = {
  exec(s: string) {
    n++;
    return null;
  },
};
const objHit: any = {
  exec(s: string) {
    n++;
    return [s];
  },
};
console.log(test.call(objNull, "q"), test.call(objHit, "q"), n);
try {
  test.call(86, "q");
} catch (e) {
  console.log("primitive threw", e instanceof TypeError);
}
try {
  test.call({}, "q");
} catch (e) {
  console.log("no exec threw", e instanceof TypeError);
}
