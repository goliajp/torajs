// The declared type a generic call's result flows into binds the type
// parameters no argument reaches: a return position, a parameter, an
// assignment to a declared binding.
class Stack<T> {
  items: T[] = [];
  push(x: T): void { this.items.push(x); }
  top(): T { return this.items[this.items.length - 1]; }
}
function mk<T>(): T[] { return []; }
function sum(a: number[]): number { let t = 0; for (const v of a) t += v; return t; }
function fresh(): Stack<string> { return new Stack(); }
function nums(): number[] { return mk(); }
function useStack(s: Stack<number>): number { s.push(7); return s.top() + 1; }
const f = fresh();
f.push("a");
console.log(f.top().toUpperCase());
const n = nums();
n.push(5);
n.push(0.5);
console.log(sum(n), sum(mk()));
console.log(useStack(new Stack()));
let later: Stack<boolean> = new Stack();
later.push(false);
later = new Stack();
later.push(true);
console.log(later.top(), later.items.length);
