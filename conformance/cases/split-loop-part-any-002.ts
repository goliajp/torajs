// same, while builtin calls dispatch at run time
const w: any = JSON.parse("1");
const c = w.constructor;
function viaLet(s: string): any[] {
  const out: any[] = [];
  for (const p of s.split(",")) {
    let x: any = p;
    out.push(x);
  }
  return out;
}
function viaMap(s: string): Map<any, any> {
  const m: Map<any, any> = new Map();
  for (const p of s.split(",")) m.set(p, p);
  return m;
}
function viaReturn(s: string): any {
  for (const p of s.split(",")) {
    if (p.length > 2) return p;
  }
  return null;
}
function viaTrim(s: string): string[] {
  const out: string[] = [];
  for (const p of s.split(",")) out.push(p.trim());
  return out;
}
function viaPush(s: string): string[] {
  const out: string[] = [];
  for (const p of s.split(",")) out.push(p);
  return out;
}
const src = "alpha,be,gamma,de,epsilon";
console.log(JSON.stringify(viaLet(src)));
const m = viaMap(src);
console.log(m.size, JSON.stringify([...m.keys()]), m.get("gamma"));
console.log(viaReturn("a,bb,ccc,dddd"));
console.log(JSON.stringify(viaTrim(" a , bb,ccc  ,  d")));
console.log(JSON.stringify(viaPush(src)));
console.log(typeof c);
