// a variable whose value has more members than its type names
const x = { a: "1", b: "2" };
const o: { a: string } = x;
console.log(new URLSearchParams(o).toString());
// members enumerate in the order the value has them, not the type's
const o2: { a: string; b: string } = { b: "1", a: "2" };
console.log(new URLSearchParams(o2).toString());
// array index keys enumerate first, but the members evaluate in source order
const log: string[] = [];
function f(s: string): string {
  log.push(s);
  return s;
}
console.log(new URLSearchParams({ b: f("b"), 1: f("1"), 0: f("0") }).toString(), log.join(","));
// a later duplicate key keeps the first one's place
console.log(new URLSearchParams({ a: "1", b: "2", a: "3" }).toString());
// an any argument
const anyRec: any = { k: "v", n: 5 };
console.log(new URLSearchParams(anyRec).toString());
const anyPairs: any = [["p", "q"], ["r", 1]];
console.log(new URLSearchParams(anyPairs).toString());
const anyStr: any = "?s=1&t";
console.log(new URLSearchParams(anyStr).toString());
const anyParams: any = new URLSearchParams("m=1&m=2");
console.log(new URLSearchParams(anyParams).toString());
const anyUndef: any = undefined;
console.log(new URLSearchParams(anyUndef).toString() === "");
const anyNum: any = 42;
console.log(new URLSearchParams(anyNum).toString());
try {
  const bad: any = [["a", "b", "c"]];
  new URLSearchParams(bad);
} catch (e) {
  console.log("three", e instanceof TypeError);
}
try {
  const bad: any = ["ab"];
  new URLSearchParams(bad);
} catch (e) {
  console.log("not a sequence", e instanceof TypeError);
}
// a union-typed argument
function mk(init: string | Record<string, string>): string {
  return new URLSearchParams(init).toString();
}
console.log(mk("a=b"), mk({ c: "d" }));
// Object.entries
const src = { e: "1", f: "x y" };
console.log(new URLSearchParams(Object.entries(src)).toString());
// a Map is iterable
console.log(new URLSearchParams(new Map([["mk", "mv"]])).toString());
