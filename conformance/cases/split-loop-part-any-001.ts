// split / replace / trim parts entering the any world through each entry
function viaLet(s: string): any[] {
  const out: any[] = [];
  for (const p of s.split(",")) {
    let x: any = p;
    out.push(x);
  }
  return out;
}
function viaField(s: string): any {
  const o: any = {};
  let k = 0;
  for (const p of s.split(",")) {
    o["f" + k] = p;
    o.last = p;
    k++;
  }
  return o;
}
function viaLit(s: string): any[] {
  const out: any[] = [];
  for (const p of s.split(",")) {
    const a: any[] = [p];
    out.push(a);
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
function viaTrim(s: string): any[] {
  const out: any[] = [];
  for (const p of s.split(",")) {
    let x: any = p.trim();
    out.push(x);
  }
  return out;
}
function viaReplace(s: string): any[] {
  const out: any[] = [];
  s.replace(/[a-z]+/g, (m: string) => {
    let x: any = m;
    out.push(x);
    return m;
  });
  return out;
}
const src = "alpha,be,gamma,de,epsilon";
console.log(JSON.stringify(viaLet(src)));
console.log(JSON.stringify(viaField(src)));
console.log(JSON.stringify(viaLit(src)));
const m = viaMap(src);
console.log(m.size, JSON.stringify([...m.keys()]), m.get("gamma"));
console.log(viaReturn("a,bb,ccc,dddd"));
console.log(JSON.stringify(viaTrim(" a , bb,ccc  ,  d")));
console.log(JSON.stringify(viaReplace("one two three")));
