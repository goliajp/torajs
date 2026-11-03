let p = 3, q = p + 1;
let [x, y] = [1, 2];
const { k } = { k: 7 };
var [v = 5, ...w] = [undefined, 6];
export function read(): string {
  return [p, q, x, y, k, v, w.join("+")].join(" ");
}
export function bump(): void {
  p += 10;
  y += 10;
}
console.log("m runs", p, q, x, y, k, v);
