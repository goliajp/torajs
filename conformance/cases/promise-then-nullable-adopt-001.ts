// A handler on a promise of a nullable value returns a promise: the
// derived promise adopts it, so the next await reads the number, not
// a promise.
class S {
  tag: string;
  constructor(t: string) {
    this.tag = t;
  }
}
const pick: S | null = process.argv.length > 100 ? new S("n") : null;
async function maybe(): Promise<S | null> {
  return pick;
}

async function main(): Promise<void> {
  const n: number = await maybe().then((v): Promise<number> => Promise.resolve(v === null ? 7 : 8));
  console.log("adopted", n + 1);
  const s: S = await maybe().then((v): S => new S(v === null ? "none" : v.tag));
  console.log("class", s.tag);
}
main();
