// the left side of an instanceof is evaluated before its right side is
// read (§13.10.1): an await there suspends the run function first, and
// only then does reading the module's class K raise, K still in its
// dead zone (§8.1.1.1 step 4). bun reads K early without raising
const seen: string[] = [];
let ticks = 0;
const p: Promise<object> = Promise.resolve({});
Promise.resolve(0).then((): void => {
  ticks++;
});
try {
  seen.push("instanceof " + ((await p) instanceof K));
} catch (e) {
  seen.push("instanceof " + (e instanceof ReferenceError) + " ticks " + ticks);
}
class K {}
seen.push("after " + ((await p) instanceof K) + " " + ((await Promise.resolve(new K())) instanceof K));
export function report(): string {
  return seen.join(", ");
}
