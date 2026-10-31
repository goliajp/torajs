// A method with a default parameter that goes through `super` runs
// with the receiver `.call` / `.apply` names as `this` (§20.2.3.3),
// directly, through `super`, and through a foreign receiver that runs
// its receiver-polymorphic twin; the default fills only an absent
// argument
class A {
  a: number = 1;
  k(x: number, y: number = 2) {
    return "A" + x + ":" + y + ":" + this.a;
  }
}
class B extends A {
  k(x: number, y: number = 3) {
    return "B" + x + ":" + y + ":" + this.a + "/" + super.k(x);
  }
  j(x: number, y: number = 4) {
    return "J" + x + ":" + y + ":" + this.a + "/" + super.k(x, y);
  }
}
const b = new B();
console.log(b.k(1), b.k(1, 5), b.j(1), b.j(1, 6));
console.log(B.prototype.k.call(b, 1), B.prototype.k.call(b, 1, 7, 8));
console.log(B.prototype.k.call({ a: 6 }, 1), B.prototype.k.call({ a: 6 }, 1, undefined));
console.log(B.prototype.k.call({ a: 6 }, 1, 2, 3), B.prototype.j.call({ a: 9 }, 1));
console.log(B.prototype.k.apply({ a: 4 }, [1]), B.prototype.j.apply({ a: 5 }, [1, 2, 3]));
console.log(A.prototype.k.call({ a: 7 }, 1), A.prototype.k.call(b, 1, 2, 3));
const f = b.k;
console.log(f.call(b, 1), f.call({ a: 8 }, 1, 9));
const o: any = Object.create(b);
o.a = 11;
console.log(o.k(1), o.k(1, 2, 3), o.j(1));
