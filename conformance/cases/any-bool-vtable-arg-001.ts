class C { v: number = 0; ok(): boolean { return this.v > 0; } nn(): number { return 41 + this.v; } ss(): string { return "s"; } }
const c = new C();
const t = c.ok;
const yes: boolean = c.v === 0;
const no: boolean = c.v !== 0;
class D { show(b: boolean): string { return b ? "T" : "F"; } }
class E2 extends D { show(b: boolean): string { return b ? "t" : "f"; } }
const d0 = new D();
const d1: D = c.v === 0 ? new E2() : new D();
console.log(d0.show(t.call(c)), d1.show(t.call(c)));
class G<T> { x: T; constructor(x: T) { this.x = x; } pick(b: boolean): string { return b ? "T" : "F"; } }
const gg = new G<number>(1);
console.log(gg.pick(t.call(c)));
