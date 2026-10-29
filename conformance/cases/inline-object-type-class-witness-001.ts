// Class instances whose members match an object type written in place
// are values of that type, whatever their layout.
class B { get val() { return 1; } }
class Half { get val() { return 0.5; } }
class Field { val = 7; }
class Later { tag = "t"; val = 3; }
class Pair {
  constructor(private a: number, private b: number) {}
  get val() { return this.a + this.b; }
  sum(k: number) { return (this.a + this.b) * k; }
}
function f(x: { val: number }) { return x.val; }
console.log(f(new B()), f(new Half()), f(new Field()), f(new Later()), f({ val: 4 }));
function g(x: { val: number; sum(k: number): number }) { return x.val + x.sum(2); }
console.log(g(new Pair(1, 2)), g({ val: 1, sum: (k: number) => k * 10 }));
const items: { val: number }[] = [new B(), new Field(), new Pair(2, 3), { val: 0.25 }];
let total = 0;
for (const it of items) total += it.val;
console.log(total);
function first(): { val: number } { return new Half(); }
console.log(first().val + 1);
let slot: { val: number } = new Field();
console.log(slot.val);
slot = new Pair(5, 5);
console.log(slot.val);
function bump(x: { val: number }) { x.val = x.val + 1; return x.val; }
const fld = new Field();
console.log(bump(fld), fld.val);
try {
  bump(new B());
} catch (e) {
  console.log((e as Error).constructor.name);
}
