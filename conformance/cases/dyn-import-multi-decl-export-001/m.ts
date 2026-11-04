console.log("m runs");
export let a = 1, b = a + 1;
export var h = 3, i = 4;
export const [c, , d = 9, ...r] = [5, 0, undefined, 6, 7];
export const { e, f: g, nest: { x } } = { e: "e", f: "f", nest: { x: "x" } };
export let n = 0, m = 1;
export function inc(): void {
  n++;
  m++;
}
