// A read of a class accessor answers what its getter returns, so a
// fractional getter result must survive into a `number` slot.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v }
  get val(): T { return this.v }
}
function viaGeneric(b: Box<number>): number { return b.val + 1 }
console.log(viaGeneric(new Box<number>(1.5)), viaGeneric(new Box(2)), viaGeneric(new Box(2.25)))
