function walk(ds: any, n: number, c0: string): any {
  const vs: any[] = Object.values(ds);
  let hit: any = "none";
  for (const d of vs) {
    const f: any = d.value;
    if (typeof f === "function" && f.name.length === n && f.name[0] === c0) hit = f;
  }
  return hit;
}
const O: any = Object;
const ds: any = O.getOwnPropertyDescriptors(String.prototype);
const f: any = walk(ds, 5, "m");
console.log(typeof f === "function" ? f.call("abc", /b/).index : f);
