// an instance of one class held by a value of another class type
class N { x: number = 1; sum(): number { return this.x + 100; } }
class P { x: number; constructor(x: number) { this.x = x; } sum(): number { return 7; } }
const v: any = JSON.parse('"pv"');
const n1: N = new P(v);
console.log(n1.x, typeof n1.x);
const n2: N = new N();
const p2: P = n2;
p2.x = v;
console.log(n2.x, typeof n2.x);
