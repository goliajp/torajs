console.log("lib runs");
export let n = 0, m = 1;
export const [p, , q = 8, ...more] = [1, 2, undefined, 4];
export const { s, t: u, deep: { w } } = { s: "s", t: "t", deep: { w: "w" } };
export function inc(): void {
  n++;
  m += 2;
}
