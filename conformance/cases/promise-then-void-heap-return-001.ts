// A promise that settles with nothing hands its `.then` / `.catch`
// handler's return to the derived promise whatever it is: a class
// instance, an object, an array, a Map, a Set, a Date, a RegExp, a
// nullable instance, or a promise (adopted). Each result is read back
// through its own type.
class S {
  tag: string;
  constructor(t: string) {
    this.tag = t;
  }
}
async function none(): Promise<void> {}
async function fails(): Promise<void> {
  throw new Error("no");
}
const pick: S | null = process.argv.length > 100 ? new S("n") : null;

async function main(): Promise<void> {
  const a: S = await none().then(() => new S("cls"));
  console.log("class", a.tag);
  const b: { k: number } = await none().then((): { k: number } => ({ k: 4 }));
  console.log("object", b.k);
  const c: number[] = await none().then((v): number[] => [3, 1, 2]);
  console.log("array", c.length, c[0]);
  const d: Map<string, number> = await none().then((): Map<string, number> => new Map([["a", 3]]));
  console.log("map", d.get("a"));
  const e: Set<number> = await Promise.resolve().then((): Set<number> => new Set([1, 2, 2]));
  console.log("set", e.size);
  const f: Date = await Promise.resolve().then((v): Date => new Date(86400000));
  console.log("date", f.getTime());
  const g: RegExp = await none().then((): RegExp => /ab+/);
  console.log("regexp", g.source, g.test("abbb"));
  const h: S | null = await none().then((): S | null => pick);
  console.log("nullable", h === null ? "null" : h.tag);
  const i: number = await none().then((): Promise<number> => Promise.resolve(7));
  console.log("promise", i + 1);
  const j = await fails().catch(() => new S("caught"));
  console.log("catch class", j === undefined ? "none" : (j as S).tag);
  const k = await fails().catch((): Map<string, number> => new Map([["z", 26]]));
  console.log("catch map", k === undefined ? "none" : (k as Map<string, number>).get("z"));
}
main();
