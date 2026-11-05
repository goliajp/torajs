// a store of an any value into one class leaves an unrelated class's field a number
class A { x: number; constructor(x: number) { this.x = x; } }
class B { x: number; constructor(x: number) { this.x = x; } }
const raw: any = JSON.parse('"7"');
const a = new A(raw);
console.log(a.x, typeof a.x);
const bs: B[] = [];
for (let i = 0; i < 1000; i++) bs.push(new B(i));
let s = 0;
for (let r = 0; r < 200; r++) {
  for (let i = 0; i < bs.length; i++) s += bs[i].x;
}
console.log(s);
