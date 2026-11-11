// Literal member names across `any`, nesting, generics, heritage and
// an index signature.
interface Q { "x:y": number; t: { "in:ner": string } }
const a: any = { "x:y": 11, t: { "in:ner": "deep" } };
const q: Q = a;
console.log(q["x:y"], q.t["in:ner"]);
const m: Q = { "x:y": 1, t: { "in:ner": "lit" } };
const b: any = m;
console.log(b["x:y"], b.t["in:ner"], JSON.stringify(m), Object.keys(m).join(","));
interface Box<T> { "v:al": T; "n-1": number }
function unbox<T>(x: Box<T>): T { return x["v:al"]; }
console.log(unbox({ "v:al": "s", "n-1": 1 }), unbox<number>({ "v:al": 4, "n-1": 2 }));
interface A { "a-b": number }
interface B extends A { ["c d"]: string }
const bb: B = { "a-b": 1, "c d": "e" };
console.log(bb["a-b"], bb["c d"], JSON.stringify(bb));
interface M { "do-it"(x: number): number; "go"?(): string }
const mm: M = { "do-it"(x: number) { return x + 1; } };
console.log(mm["do-it"](2), mm.go === undefined);
interface D { [k: string]: number; "a-b": number }
const d: D = { "a-b": 2, z: 3 };
console.log(d["a-b"] + d.z);
const cp = { ...bb, "x-y": 9 };
console.log(cp["a-b"], cp["x-y"]);
