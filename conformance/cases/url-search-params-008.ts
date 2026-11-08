// a subclass with the implicit constructor hands its arguments on
class Q extends URLSearchParams {}
console.log(new Q({ a: "1", b: "x y" }).toString());
console.log(new Q("?s=1&t").toString());
console.log(new Q([["p", "q"], ["r", "s"]]).toString());
console.log(new Q().toString() === "");
console.log(new Q(new URLSearchParams("m=1&m=2")).toString());
const rec: Record<string, string> = { k: "v" };
console.log(new Q(rec).toString());
const q = new Q({ z: "26", y: "25" });
q.append("x", "24");
q.sort();
console.log(q.toString(), q.size, q.get("y"));
for (const [k, v] of q.entries()) {
  console.log(k, v);
}
console.log([...q.keys()].join(","), [...q.values()].join(","));
console.log(q instanceof Q, q instanceof URLSearchParams);
// another URLSearchParams, or a subclass instance, as the init
console.log(new URLSearchParams(new URLSearchParams("n=1&n=2")).toString());
console.log(new URLSearchParams(q).toString(), new Q(q).get("z"));
