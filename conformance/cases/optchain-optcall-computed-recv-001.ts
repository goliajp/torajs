// An optional call through a computed member or a getter passes the
// receiver, evaluates it once, and reads the getter once.
const Z = process.argv.length > 99 ? 1 : 0;
function show(tag: string, v: unknown): void {
  console.log(tag, String(v), typeof v, v === undefined, v === null);
}
const o: any = { x: 4, m() { return this.x; } };
const km = Z === 0 ? "m" : "x";
const kz = Z === 0 ? "zz" : "x";
show("any-index-this", o[km]?.());
show("any-index-absent", o[kz]?.());
const rec: Record<string, (() => number) | undefined> = { one: () => 1, none: undefined };
const k1 = Z === 0 ? "one" : "x";
const k2 = Z === 0 ? "none" : "x";
show("rec-hit", rec[k1]?.());
show("rec-undef", rec[k2]?.());
show("rec-nokey", rec[kz]?.());
const fs: (() => number)[] = [() => 10, () => 20];
show("arr-hit", fs[Z + 1]?.());
let reads = 0;
class G {
  v = 3;
  get m(): (() => number) | undefined {
    reads += 1;
    return this.v > 0 ? () => 42 : undefined;
  }
}
const g = new G();
show("getter-hit", g.m?.());
g.v = -1;
show("getter-undef", g.m?.());
console.log("reads", reads);
let made = 0;
function mkAny(): any {
  made += 1;
  return { y: 9, f() { return this.y; } };
}
const kf = Z === 0 ? "f" : "y";
show("temp-recv", mkAny()[kf]?.());
console.log("made", made);
