// Reflect.get of a number field some write left holding a string
class A { x: number = 1; }
class P { x: number; constructor(x: any) { this.x = x; } }
class Q { x: number = 2; setX(w: any) { this.x = w; } }
const v: any = JSON.parse('"s"');
const a = new A();
(a as any).x = v;
console.log(Reflect.get(a, "x"), a.x);
const p = new P(v);
console.log(Reflect.get(p, "x"), typeof Reflect.get(p, "x"));
const q = new Q();
console.log(Reflect.get(q, "x"));
q.setX(v);
let s = 0;
for (let i = 0; i < 2; i++) s += Reflect.get(q, "x");
console.log(s);
