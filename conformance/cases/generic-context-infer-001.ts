// A type parameter no argument reaches is inferred from the declared
// type the call's result is bound to.
class Stack<T> {
  items: T[] = [];
  push(x: T): void { this.items.push(x); }
  top(): T { return this.items[this.items.length - 1]; }
}
const s: Stack<number> = new Stack();
s.push(1.5);
s.push(2);
console.log(s.top() * 2, s.items.length, s.items);
function mk<T>(): T[] { return []; }
const xs: number[] = mk();
xs.push(3);
xs.push(4.25);
console.log(xs[0] + xs[1], xs.length);
const names: string[] = mk();
names.push("a");
console.log(names[0].toUpperCase(), names);
const maybe: Stack<string> | null = new Stack();
maybe.push("m");
console.log(maybe.top(), maybe.items.length);
