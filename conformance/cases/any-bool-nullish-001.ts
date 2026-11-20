class C { v: number = 0; ok(): boolean { return this.v > 0; } nn(): number { return 41 + this.v; } ss(): string { return "s"; } }
const c = new C();
const t = c.ok;
const yes: boolean = c.v === 0;
const no: boolean = c.v !== 0;
const m = new Map<string, boolean>(); m.set("a", true);
console.log(m.get("zz") ?? t.call(c));
const arr: boolean[] = [true];
console.log(arr[5] ?? t.call(c));
arr.pop();
console.log(arr.pop() ?? t.call(c));
interface O { f?: boolean }
const o: O = {};
console.log(o.f ?? t.call(c));
let nb: boolean | undefined = undefined;
if (c.v === 0) nb = undefined;
console.log(nb ?? t.call(c));
let nl: boolean | null = null;
console.log(nl ?? t.call(c));
console.log(arr.find((x) => x) ?? t.call(c));
const xs = [true].map((x) => x);
console.log(xs.at(9) ?? t.call(c));
