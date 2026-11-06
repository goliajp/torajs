// an object literal's async and generator methods, written in an if
// branch and a try block, read off the literal's prototype; a default
// and an async body pass the method's receiver on
const sup: any = { base: "sup", who() { return "who:" + this.tag; } };
if (sup) {
  const o: any = Object.setPrototypeOf({
    tag: "if",
    *g(d = super.who()) { yield d; yield super.base; },
    async a() { return super.who(); },
  }, sup);
  console.log([...o.g()].join(","));
  o.a().then((v: string) => console.log("async", v));
}
try {
  const p = { tag: "try", async a(x = super.who()) { return x + "|" + super.who(); } };
  Object.setPrototypeOf(p, sup);
  p.a().then((v: string) => console.log("async", v));
} catch (e) {
  console.log("caught");
}
