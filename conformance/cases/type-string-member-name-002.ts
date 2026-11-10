// Literal member names in type aliases and object type literals,
// including names holding the characters an annotation is split at.
type T = { "a-b": string; "c|d"?: number; 2.0: string; "(x)": number };
const o: T = { "a-b": "hi", 2: "two", "(x)": 5 };
console.log(o["a-b"], o["c|d"], o[2], o["2"], o["(x)"]);
const arr: { 'k': number; "x y": number }[] = [{ k: 1, "x y": 2 }, { k: 3, "x y": 4 }];
let s = 0;
for (const e of arr) s += e.k * 10 + e["x y"];
console.log(s);
function g(p: { "a,b": number; "<t>": string; ["c?"]: boolean }): string {
  return p["<t>"] + p["a,b"] + p["c?"];
}
console.log(g({ "a,b": 9, "<t>": "z", "c?": true }));
function mk(): { "r-s": string; n: number } { return { "r-s": "ret", n: 1 }; }
console.log(mk()["r-s"]);
const xs: { "p:q": number }[] = [];
for (let i = 0; i < 3; i++) xs.push({ "p:q": i * i });
console.log(xs.map((e) => e["p:q"]).join(","));
const { "p:q": first = 7 } = xs[1];
console.log(first);
