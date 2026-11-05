function tick<T>(label: string, v: T): T {
  console.log("eval", label);
  return v;
}
export let a: number = tick("a", 1), b = tick("b", 2);
export var h = tick("h", 10), i = tick("i", 11);
export const [c, , d = tick("d", 9), ...r] = tick("arr", [3, 0, undefined, 5, 6]);
export const {
  e,
  f: g,
  nest: { x, y: [y0, y1 = 7] },
  ...rest
} = tick("obj", { e: 1, f: 2, nest: { x: 3, y: [4] }, p: 5, q: 6 });
export let n = 0, m = 1;
export function inc(): void {
  n++;
  m++;
}
