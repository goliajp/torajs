// a store of an any value into a class field, read through related and
// unrelated class types
class P { x: number; constructor(x: number) { this.x = x; } }
class S extends P { y: number = 1; constructor(x: number) { super(0); this.x = x; } }
class Q { x: number = 5; }
const v: any = JSON.parse('"seven"');

// written through the subclass, read through the parent type
const s = new S(v);
const asP: P = s;
console.log(asP.x, typeof asP.x);

// written through the parent type, read through the subclass type
const s2 = new S(1);
const p2: P = s2;
p2.x = v;
console.log(s2.x, typeof s2.x);

// an unrelated class keeps its number
const q = new Q();
let t = 0;
for (let i = 0; i < 3; i++) t += q.x;
console.log(t);

// a class written through its own type
const p3 = new P(v);
console.log(p3.x, typeof p3.x);
