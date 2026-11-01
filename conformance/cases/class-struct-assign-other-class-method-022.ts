// An instance of another class behind an interface that names only a
// field, cast to a class type inside a function checked before the
// instance is stored, and inside a generic function's specializations,
// runs the method of the class it was made from.
class N {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
class P {
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
interface I {
  x: number;
}
function early(i: I): number {
  return (i as N).sum();
}
function pick<T>(i: I, tag: T): string {
  return String(tag) + ":" + (i as N).sum();
}
console.log("own", new N().sum());
const i: I = new P();
console.log("early", early(i));
console.log("generic", pick(i, 1), pick(i, "s"));
const all: I[] = [new N(), new P()];
for (const v of all) {
  console.log("each", (v as N).x, (v as N).sum());
}
