// split parts read by any-world consumers that only look at them
function eqs(s: string, probe: any): string {
  let r = "";
  for (const p of s.split(",")) {
    r += (probe === p ? "S" : "s") + (probe == p ? "L" : "l") + (p == probe ? "R" : "r") + (probe !== p ? "n" : "N") + ";";
  }
  return r;
}
function keyed(s: string, o: any): string {
  let r = "";
  for (const p of s.split(",")) r += String(o[p]) + ",";
  return r;
}
function viaIndex(s: string): any {
  const o: any = {};
  let k = 0;
  for (const p of s.split(",")) {
    o["f" + k] = p;
    k++;
  }
  return o;
}
function viaAnyArr(s: string): any[] {
  const out: any[] = [];
  let k = 0;
  for (const p of s.split(",")) {
    out[k] = p;
    k++;
  }
  return out;
}
function viaAnyPush(s: string): any[] {
  const out: any[] = [];
  for (const p of s.split(",")) out.push(p);
  return out;
}
const o: any = { bb: 1, ccc: 2 };
console.log(eqs("a,bb,ccc", "bb"));
console.log(keyed("a,bb,ccc", o));
console.log(JSON.stringify(viaIndex("x,yy,zzz")));
console.log(JSON.stringify(viaAnyArr("x,yy,zzz")));
console.log(JSON.stringify(viaAnyPush("x,yy,zzz")));
