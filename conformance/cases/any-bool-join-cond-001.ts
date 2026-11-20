class C { v: number = 0; ok(): boolean { return this.v > 0; } nn(): number { return 41 + this.v; } ss(): string { return "s"; } }
const c = new C();
const t = c.ok;
const yes: boolean = c.v === 0;
const no: boolean = c.v !== 0;
const g = (): string => {
  if (yes && t.call(c)) return "yes";
  return "no";
};
if (yes && t.call(c)) console.log("yes"); else console.log("no");
console.log(g());
