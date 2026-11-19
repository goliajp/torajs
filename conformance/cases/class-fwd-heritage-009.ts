// `export default class B extends A` written before `class A`: the
// default export's class definition reads `A` before it is initialized
// (§15.7.14, §9.1.1.1.6) and throws where it is written. bun runs on,
// so this case declares its output.
// exit-code: 1
console.log("pre");
export default class B extends A {
  m() {
    return 1;
  }
}
class A {}
console.log("post", new B().m());
