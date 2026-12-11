// premise probe: the descriptor bag read through the static held as a value hands out a protocol method no key names
const g = Object.getOwnPropertyDescriptors;
const ds: any = g(String.prototype);
const vs: any[] = Object.values(ds);
let hit = -1;
for (const d of vs) {
  const f: any = d.value;
  if (typeof f === "function" && f.name.length === 5 && f.name[0] === "m") {
    hit = f.call("abc", /b/).index;
  }
}
console.log(hit);
