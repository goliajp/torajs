// A getter declared to return a class instance answers that class, as
// a field of the class type does: a method, a getter and a private
// field read through it resolve on the class (ECMA-262 §10.2.1
// OrdinaryCallEvaluateBody returns the getter's value, an instance).
class Point {
  #x: number;
  y: number;
  constructor(x: number, y: number) {
    this.#x = x;
    this.y = y;
  }
  sum(): number {
    return this.#x + this.y;
  }
  get x(): number {
    return this.#x;
  }
}
class Holder {
  #p: Point = new Point(1, 2);
  #none: Point | null = null;
  get point(): Point {
    return this.#p;
  }
  get maybe(): Point | null {
    return this.#none;
  }
  get self(): Holder {
    return this;
  }
}
class Sub extends Holder {}
const h = new Holder();
console.log(h.point.sum(), h.point.x, h.point.y);
console.log(h.self.point.sum());
const m = h.maybe;
console.log(m === null ? "null" : m.sum());
const s = new Sub();
console.log(s.point.sum(), s.self.point.x, s.point instanceof Point);
