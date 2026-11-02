// Only one override reads argument values; the base and the other
// override never spell `arguments`, and every row still answers its
// own parameters.
class Shape {
  area(w: number, h?: number): string {
    return "shape " + w * (h ?? 0);
  }
}
class Rect extends Shape {
  area(w: number, h?: number): string {
    return "rect " + w * (h ?? 0);
  }
}
class Tri extends Shape {
  area(w: number, h?: number): string {
    let s = "tri n=" + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += " " + arguments[i];
    return s + " = " + (w * (h ?? 0)) / 2;
  }
}
const xs: Shape[] = [new Shape(), new Rect(), new Tri()];
for (const x of xs) {
  console.log(x.area(2, 3));
  console.log(x.area(4, 5, 6, 7));
  console.log(x.area(8));
}
const t = new Tri();
console.log(t.area(1, 2, 3));
console.log(t.area(1));
