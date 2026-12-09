// A handler with a typed parameter returns a value of another kind:
// the derived promise settles with it, a Map, a Set, a Date, a RegExp,
// a nullable instance, or an instance of the receiver's own class.
class S {
  tag: string;
  constructor(t: string) {
    this.tag = t;
  }
}
async function num(): Promise<number> {
  return Number(process.argv.length > 100 ? 9 : 2);
}
async function cls(): Promise<S> {
  return new S("s0");
}

async function main(): Promise<void> {
  const a: Map<string, number> = await num().then((v: number): Map<string, number> => new Map([["a", v]]));
  console.log("map", a.get("a"));
  const b: Set<number> = await num().then((v: number): Set<number> => new Set([v, v + 1]));
  console.log("set", b.size);
  const c: Date = await num().then((v: number): Date => new Date(v * 1000));
  console.log("date", c.getTime());
  const d: RegExp = await cls().then((v: S): RegExp => new RegExp(v.tag + "+"));
  console.log("regexp", d.source);
  const e: S | null = await num().then((v: number): S | null => (v > 5 ? new S("big") : null));
  console.log("nullable", e === null ? "null" : e.tag);
  const f: S = await cls().then((v: S): S => new S(v.tag + "!"));
  console.log("same class", f.tag);
}
main();
