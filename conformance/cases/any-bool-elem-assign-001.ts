class C { v: number = 0; ok(): boolean { return this.v > 0; } nn(): number { return 41 + this.v; } ss(): string { return "s"; } }
const c = new C();
const t = c.ok;
const yes: boolean = c.v === 0;
const no: boolean = c.v !== 0;
const flags: boolean[] = [true, true];
flags[0] = t.call(c);
console.log(flags[0], flags, !flags[0], String(flags[0]), JSON.stringify(flags));
if (flags[0]) console.log("yes"); else console.log("no");
