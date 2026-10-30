// §28.1.6 Reflect.get / §28.1.13 Reflect.set — a class accessor runs
// against the explicit receiver, not the struct that declares it
class C {
  a: number = 1;
  get g(): number { return this.a + 10; }
  set g(v: number) { this.a = v; }
}
console.log(Reflect.get(new C(), "g", { a: 30 }));
console.log(Reflect.get(Object.create(new C()), "g", { a: 70 }));
console.log(Reflect.get(new C(), "g"));
const rr: any = { a: 0 };
Reflect.set(new C(), "g", 44, rr);
console.log(rr.a, rr.hasOwnProperty("g"));
const own = new C();
console.log(Reflect.get(own, "g", own));
