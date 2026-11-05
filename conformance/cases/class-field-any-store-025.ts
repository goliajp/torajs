// a class whose method returns another class's instance stands where a
// class whose same method returns its own is expected; the instance it
// hands back is written an any value through the expected class's type
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
class P { get(): A { return new A(); } }
class Q { b: B = new B(); get(): B { return this.b; } }
const q = new Q();
const p: P = q;
const a = p.get();
a.x = v;
let t = 0;
for (let i = 0; i < 3; i++) t += q.b.x;
console.log(t, typeof q.b.x);
