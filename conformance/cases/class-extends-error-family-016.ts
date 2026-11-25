class UE extends Error {
  tag: string; nt: string;
  constructor(m: string) { super(m); this.tag = this.kind(); this.nt = new.target.name; }
  kind(): string { return "UE"; }
}
const B: any = UE;
class E extends B { kind(): string { return "E"; } }
const e: any = new E("m");
console.log(e.tag, e.nt, e.stack.split("\n")[0]);
function mk(k: number): any {
  class F extends UE { kind(): string { return "F" + k; } }
  return new F("m");
}
const f: any = mk(1);
console.log(f.tag, f.nt, f.stack.split("\n")[0]);
class G extends UE { kind(): string { return "G"; } }
const g: any = new G("m");
console.log(g.tag, g.nt, g.stack.split("\n")[0]);
const P: any = Error;
class H extends P {}
H.prototype.name = "HN";
const h: any = new H("m");
console.log(h.stack.split("\n")[0], String(h), h.name);
