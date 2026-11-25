class UE extends Error {
  tag: string; nt: string; seen: boolean;
  constructor(m: string, public extra: number = 3) {
    super("u:" + m);
    this.tag = this.kind(); this.nt = new.target.name; this.seen = this instanceof UE;
  }
  kind(): string { return "UE"; }
}
class UE2 extends UE { constructor(m: string) { super(m, 9); (this as any).two = this.message; } }
const B: any = UE2;
class E extends B { kind(): string { return "E"; } }
const e: any = new E("m");
console.log(e.tag, e.nt, e.seen, e.extra, e.two, e.message, Object.keys(e).join(","), e instanceof UE2, (Error as any).isError(e), String(e));
function mk(k: number): any {
  class F extends UE2 { kind(): string { return "F" + k; } }
  return new F("m");
}
const f: any = mk(1);
console.log(f.tag, f.nt, f.seen, f.extra, f.two, f.message, Object.keys(f).join(","), String(f));
const direct = new UE2("d");
console.log(direct.tag, direct.nt, direct.extra, (direct as any).two, Object.keys(direct).join(","));
