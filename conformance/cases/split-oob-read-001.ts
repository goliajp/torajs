// reading past the end of a split result answers undefined (§10.1.8.1)
const p = "/a?b".split("?");
console.log(p[5], p[-1], p[p.length]);
let i = 0;
for (let k = 0; k < 5; k++) i++;
console.log(p[i]);
const half = 0.5 + p.length * 0;
console.log(p[half]);
let out = "";
for (let j = 0; j <= p.length; j++) out += String(p[j]) + ";";
console.log(out);
console.log("ab".split("")[5]);
const s = "/a?b";
console.log(s.split("?")[5], "/a?b".split("?")[5]);
const v = "x=a,b".slice(2);
console.log(v.split(",")[5]);
console.log("x" + p[5], `t=${p[5]}`, [p[0], p[5]].join("-"));
console.log(p.at(5), p.at(-9), p.at(5) === undefined, p.at(-1));
function field(line: string, k: number): string {
  const f = line.split(",");
  return f[k];
}
const r = field("a,b", 3);
console.log(r === undefined, r, field("a,b", 1));
