// Two async functions with same-named locals of different types: each
// call's callback is typed from its own function's local.
class Bag {
  map(cb: (s: string) => void): void {
    cb("x");
    cb("y");
  }
}
async function a1(): Promise<string> {
  const fs = new Bag();
  const out: string[] = [];
  await Promise.resolve(0);
  fs.map((s) => { out.push(s.toUpperCase()); });
  return out.join(",");
}
async function a2(): Promise<string> {
  const fs: number[] = [1, 2, 3];
  await Promise.resolve(0);
  const r = fs.map((x) => typeof x + ":" + (x + 1));
  return r.join(",");
}
async function main(): Promise<void> {
  console.log("async", await a1(), await a2());
}
main();
