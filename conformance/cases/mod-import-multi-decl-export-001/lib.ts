export let a = 1, b = a + 1;
export const [c, d] = [3, 4];
export const { e } = { e: 5 };
export var [f = 6, ...g] = [undefined, 7, 8];
export function bump(): void {
  a += 10;
}
console.log("lib runs", a, b, c, d, e, f, g.join("+"));
