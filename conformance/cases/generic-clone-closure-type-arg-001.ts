// a closure inside a generic body states the type argument of a call that
// has no argument to infer it from; each specialization's copy of the
// closure reads its own T, so the instantiations differ
class Box<T> {
  items: T[] = [];
  put(x: T): void {
    this.items.push(x);
  }
  first(): T {
    return this.items[0];
  }
}

function make<T>(): Box<T> {
  return new Box<T>();
}

function viaMake<T>(x: T): Box<T> {
  const build = () => {
    const b = make<T>();
    b.put(x);
    return b;
  };
  return build();
}

function viaNew<T>(x: T): Box<T> {
  const mk = () => new Box<T>();
  const b = mk();
  b.put(x);
  return b;
}

const a = viaMake(41);
console.log(a.first() + 1, typeof a.first());
const b = viaMake("x");
console.log(b.first() + 1, typeof b.first());
const c = viaNew(2);
console.log(c.first() * 3, typeof c.first());
const d = viaNew("ab");
console.log(d.first().toUpperCase(), d.first().length, typeof d.first());
