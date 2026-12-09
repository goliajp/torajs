class A { tag = "A"; }
class B { tag = "B"; extra = 1; }
class A_B { n = 7; tag = "A_B"; }
function id<T>(x: T): T { return x; }
function len<T>(x: T[]): number { return x.length; }
const u: A | B = new B();
const xs: (A | B)[] = [new A(), new B()];
const ys: A_B[] = [new A_B()];
console.log(id<A | B>(u).tag, id<A_B>(new A_B()).tag, len<A | B>(xs), len<A_B>(ys));
