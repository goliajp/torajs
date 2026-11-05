// an array of an object type admitted as an array of a class type
class C { x: number; constructor(x: number) { this.x = x; } }
class D { x: number = 3; }
const v: any = JSON.parse('"pv"');
const arr: { x: number }[] = [new C(v)];
const ds: D[] = arr;
console.log(ds[0].x, typeof ds[0].x);
