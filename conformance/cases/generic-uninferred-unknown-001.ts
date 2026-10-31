// A type parameter no passed argument reaches is inferred `unknown`,
// not an error.
function mk<T>(): T[] { return []; }
const xs = mk();
console.log(xs.length);
class Tag<T> {}
const t = new Tag();
console.log(t instanceof Tag);
class Stack<T> { items: T[] = []; push(x: T): void { this.items.push(x); } size(): number { return this.items.length; } }
const s = new Stack();
s.push(1);
s.push("two");
console.log(s.size(), s.items);
