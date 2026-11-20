class C { v: number = 0; ok(): boolean { return this.v > 0; } nn(): number { return 41 + this.v; } ss(): string { return "s"; } }
const c = new C();
const t = c.ok;
const yes: boolean = c.v === 0;
const no: boolean = c.v !== 0;
const fl = [yes, t.call(c)];
console.log(fl[1], fl, !fl[1], JSON.stringify(fl));
if (fl[1]) console.log("yes"); else console.log("no");
