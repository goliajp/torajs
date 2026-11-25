// A generic class with a generic method: the callback reads the class's
// type argument and the method's own type parameter.
class Box<T> {
  items: T[];
  constructor(items: T[]) {
    this.items = items;
  }
  fold<R>(cb: (acc: R, x: T) => R, init: R): R {
    let acc = init;
    for (const x of this.items) {
      acc = cb(acc, x);
    }
    return acc;
  }
}
const b: Box<number> = new Box<number>([1, 2, 3]);
const total = b.fold((acc, x) => acc + x, 10);
const text = b.fold((acc, x) => acc + "," + x, "s");
console.log("fold", total, text);
