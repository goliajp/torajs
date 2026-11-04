// a generic class with a default whose name the importer also declares
class Box<T = number> {
  items: T[] = [];
  add(x: T) {
    this.items.push(x);
  }
}
export function total(): number {
  const b = new Box();
  b.add(2);
  b.add(3);
  let s = 0;
  for (const v of b.items) s += v;
  return s;
}
