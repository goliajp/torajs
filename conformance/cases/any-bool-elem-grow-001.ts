class C { v: number = 0; ok(): boolean { return this.v > 0; } nn(): number { return 41 + this.v; } ss(): string { return "s"; } }
const c = new C();
const t = c.ok;
const yes: boolean = c.v === 0;
const no: boolean = c.v !== 0;
const g: boolean[] = [];
g[2] = t.call(c);
console.log(g[2], g.length, !g[2], JSON.stringify(g));
if (g[2]) console.log("yes"); else console.log("no");
