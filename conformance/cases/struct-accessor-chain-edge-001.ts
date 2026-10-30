// edges of a class accessor run against a foreign receiver: a
// primitive receiver (§28.1.6 Reflect.get passes it through as
// `this`), and heap values flowing through an inherited getter /
// setter pair in a hot loop
class C {
  get t(): string { return typeof this; }
}
console.log(Reflect.get(new C(), "t", 5), Reflect.get(new C(), "t", "s"));
console.log(Reflect.get(new C(), "t"), (Object.create(new C()) as any).t);

class H {
  items: number[] = [];
  get last(): number[] { return this.items.slice(-2); }
  set push(v: number[]) { this.items = this.items.concat(v); }
}
const h: any = Object.create(new H());
h.items = [];
let sum = 0;
for (let i = 0; i < 2000; i++) {
  h.push = [i, i + 1];
  const l = h.last;
  sum += l[0] + l[1];
  if (h.items.length > 8) h.items = h.items.slice(-4);
}
console.log(sum, h.items.length, h.hasOwnProperty("items"), h.hasOwnProperty("push"));
