// the entry declares classes whose definitions run no user code, so it
// still waits for t alone: s, with no asynchronous dependency, runs in
// the first pass while t waits at its await (§16.2.1.5.3.1
// InnerModuleEvaluation) and reads check before t sets it to true
// (spec order: t before, s body, t after, then main)
class Failure extends Error {
  constructor(m: string = "") {
    super(m);
    this.name = "Failure";
  }
}
class Check {
  same(a: boolean, b: boolean): void {
    if (a !== b) {
      throw new Failure("expected " + b + ", got " + a);
    }
  }
}
import "./t.ts";
import { check } from "./s.ts";
new Check().same(check, false);
console.log("main body", check);
