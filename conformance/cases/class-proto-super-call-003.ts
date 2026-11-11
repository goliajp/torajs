// Order and failure of a super call off a written prototype: the
// method is read before the arguments run (§13.3.6.1), a getter
// installed under the method's name runs with `this`, and a
// non-callable answer is a TypeError after the arguments ran. An
// unwritten sibling class keeps its own super call.
class A {
  m(n: number): string {
    return "A" + n;
  }
}
class B extends A {
  m(n: number): string {
    return "B>" + super.m(n);
  }
}
class P {
  m(): string {
    return "P";
  }
}
class Q extends P {
  m(): string {
    return "Q>" + super.m();
  }
}
const log: string[] = [];
function arg(): number {
  log.push("arg");
  return 7;
}
Object.defineProperty(A.prototype, "m", {
  configurable: true,
  get(this: any) {
    log.push("get " + (this instanceof B));
    return (n: number) => "G" + n;
  },
});
const b = new B();
console.log(b.m(arg()), log.join(","));
Object.defineProperty(A.prototype, "m", { value: 42 });
log.length = 0;
try {
  b.m(arg());
} catch (e) {
  console.log(e instanceof TypeError, log.join(","));
}
console.log(new Q().m());
