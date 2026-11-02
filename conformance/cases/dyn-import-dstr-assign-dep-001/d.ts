export let a: number = 1;
export let b: string = "b0";
export let pair: number[] = [];
export let w: { v: number } = { v: 0 };
console.log("d runs");
[a, b] = [2, "b1"];
({ w: { v: a } } = { w: { v: 3 } });
a = a + 1, [b] = ["b2"];
pair = [a] = [5, 6];
({ w = { v: 9 } } = { w: undefined });
export function read(): string {
  return a + " " + b + " " + pair.join("+") + " " + w.v;
}
