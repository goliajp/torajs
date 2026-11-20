class C { v: number = 0; ok(): boolean { return this.v > 0; } nn(): number { return 41 + this.v; } ss(): string { return "s"; } }
const c = new C();
const t = c.ok;
const yes: boolean = c.v === 0;
const no: boolean = c.v !== 0;
const r = yes && t.call(c);
console.log(r, !r, String(r), `${r}`, JSON.stringify([r]), JSON.stringify({ r }));
const a: any = r;
console.log(a, typeof a, a === false);
if (r) console.log("yes"); else console.log("no");
console.log(r ? "T" : "F");
