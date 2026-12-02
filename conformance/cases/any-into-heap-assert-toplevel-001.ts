// a top-level binding with no annotation that an assertion out of `any`
// initializes holds whatever the value is, read at the top level and
// from a function body, as the same binding inside a function does
function pick(k: string): any {
  if (k === "map") return new Map<string, number>([["k", 1]]);
  if (k === "big") return 7n;
  if (k === "date") return new Date(0);
  if (k === "num") return 5;
  if (k === "str") return "ab";
  return undefined;
}
const um = pick("undef") as Map<string, number> | undefined;
const nm = pick("num") as Map<string, number>;
const mm = pick("map") as Map<string, number>;
let sd = pick("str") as Date;
const dd = pick("date") as Date;
const bb = pick("big") as bigint;
const nb = pick("num") as bigint;
export const es = pick("num") as Set<number>;
const ps = pick("num") as Promise<number>;
const pr = pick("big") as RegExp;

console.log("top", typeof um, um ?? "fallback", typeof nm, nm?.size, mm.get("k"));
console.log("top", typeof sd, typeof dd, dd.getTime(), typeof bb, bb + 1n, typeof nb);
console.log("top", typeof es, es ?? "s", typeof ps, typeof pr);
async function reads(): Promise<void> {
  console.log("fn", typeof um, um ?? "fallback", typeof nm, nm?.size, mm.get("k"), mm.size);
  try {
    console.log(nm.get("k"));
  } catch (e) {
    console.log("get", e instanceof TypeError);
  }
  try {
    console.log(sd.getTime());
  } catch (e) {
    console.log("getTime", e instanceof TypeError);
  }
  console.log("fn", typeof dd, dd.getTime(), typeof bb, bb * 2n, typeof nb);
  try {
    console.log(nb + 1n);
  } catch (e) {
    console.log("add", e instanceof TypeError);
  }
  console.log("fn", typeof es, es ?? "s", `${typeof (es ?? 1)}`, typeof pr);
  console.log("await", await ps);
}
sd = new Date(1000);
reads();
