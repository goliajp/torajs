const t: (number | string)[] = [1, "x"];
export let a = 0;
a = t[0] as any;
export let xs = [1];
xs = [2, 3];
export var ys: string[] = ["p"];
ys = ["q", "r"];
export function grow() {
  xs = [4, 5, 6];
}
