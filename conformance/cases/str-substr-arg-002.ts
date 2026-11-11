// A substring view as the pattern, replacement, separator or fill
// string of a String method, and as an operand of a relational compare.
const s = "x-y";
const h = "x-yab-cab";
const d = s[1];
const ps = "k,ab-ca-b,z".split(",");
const v = ps[1];
console.log("replace", h.replace(d, "_"), h.replaceAll(d, "_"), h.replace("a", d), h.replaceAll("a", ps[2]), v.replace("a", d), v.replaceAll(d, ps[2]));
console.log("replacefn", h.replace(d, (m: string) => m + m), h.replaceAll(d, (m: string, i: number) => "<" + i + ">"));
const anyRepl: any = (m: string) => "[" + m + "]";
const anyStr: any = "#";
console.log("replaceany", h.replace(d, anyRepl), h.replaceAll(d, anyRepl), h.replace(d, anyStr), h.replaceAll(d, anyStr));
console.log("pad", "7".padStart(4, d), "7".padEnd(3, v), v.padStart(9, d), v.padEnd(9, d));
console.log("split", h.split(d), h.split(d, 2), h.split(d).length, v.split(d), v.split(d).length, "abcde".split(ps[0] as any).length);
let n = 0;
for (const x of h.split(d)) n += x.length;
console.log("splititer", n);
const empty = "a,,b".split(",")[1];
console.log("empty", h.indexOf(empty), h.lastIndexOf(empty), h.includes(empty), h.split(empty).length, h.replace(empty, "^"), "7".padStart(3, empty));
const t = "b-a";
console.log("cmp", t[0] < t[2], t[0] > t[2], t[0] <= "b", t[2] >= t[0], v < h, h > v, d.localeCompare("-"), h.localeCompare(d));
