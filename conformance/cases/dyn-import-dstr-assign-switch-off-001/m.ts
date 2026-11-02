export class Box {
  v: number;
  constructor(v: number) {
    this.v = v;
  }
}
export let s: string = "a";
export let n: number = 1;
export let k: number = 1;
console.log("m runs", s, n, k);
[s] = ["b"];
[n, k] = [2, 3];
({ k } = { k: k + 1 });
export function read(): string {
  return s + " " + n + " " + k + " " + new Box(n).v;
}
