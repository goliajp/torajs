// Split loops over an `any` receiver in a generator, an async body, a
// method, a generic function, an arrow, and nested under a string one.
function* gen(q: any) {
  for (const t of q.split("-")) yield t;
}
async function asy(q: any) {
  for (const t of q.split("-")) {
    await null;
    console.log("async", t);
  }
}
class K {
  m(q: any) {
    const p = q.split(",");
    for (let i = 0; i < p.length; i++) console.log("method", p[i]);
  }
}
function generic<T>(q: T) {
  for (const t of (q as any).split("/")) console.log("generic", t);
}
function mixed(a: string, b: any) {
  for (const t of a.split("+")) {
    for (const u of b.split("+")) console.log("mixed", t, u);
  }
}
const arrow = (q: any) => {
  for (const t of q.split(".")) console.log("arrow", t);
};
console.log([...gen("g1-g2")].join("|"));
new K().m("m1,m2");
generic("x/y");
generic(5 as any === 5 ? "z/w" : "");
mixed("a+b", "c+d");
arrow("p.q");
asy("s1-s2");
