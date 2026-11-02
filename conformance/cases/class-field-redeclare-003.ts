class A {
  x: number | string = 1;
}
class B extends A {
  x: number = 7;
}
class C extends A {
  x: string = "c";
}
const items: A[] = [new A(), new B(), new C()];
for (const it of items) console.log(it.x);
const b = new B();
console.log(b.x + 1);
