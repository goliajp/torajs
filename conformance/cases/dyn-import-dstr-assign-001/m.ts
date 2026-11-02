export var s: string = "a";
export let n: number = 1;
export let x: number = 0;
export let y: number = 0;
export let z: number = 0;
export let deep: string = "";
export let rest: number[] = [];
export let chained: number[] = [];
console.log("m runs", s, n, x, y, z, deep);
[s] = ["b"];
[n] = [2];
({ x } = { x: 3 });
[[y]] = [[8]];
[z = 9] = [] as number[];
({ q: deep = "d" } = {} as { q?: string });
[, ...rest] = [1, 2, 3];
chained = [x] = [4, 5];
export function read(): string {
  return [s, n, x, y, z, deep, rest.join("+"), chained.join("+")].join(" ");
}
console.log("m done", read());
