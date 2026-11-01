// Objects laid out otherwise than a class, held through its type,
// take field writes by name and list their own properties: an instance
// of another class reached through an interface, and an object literal.
class N {
  x = 1;
  y = 10;
  sum(): number {
    return this.x + this.y;
  }
}
class P {
  y = 20;
  x = 2;
  sum(): number {
    return this.x * 100 + this.y;
  }
}
interface I {
  x: number;
  y: number;
  sum(): number;
}
function bump(n: N): number {
  n.x += 5;
  n.y = n.y * 2;
  return n.sum();
}
const fromClass: I = new P();
const fromLiteral: I = { y: 30, x: 3, sum: () => 77 };
const all: N[] = [new N(), fromClass as N, fromLiteral as N];
for (const n of all) {
  console.log(bump(n), n.x, n.y, JSON.stringify(n), Object.keys(n).join(","));
}
const maybe: N | null = fromClass as N;
console.log(maybe?.x, maybe?.y);
console.log(fromClass.x, fromClass.y, fromLiteral.x, fromLiteral.y);
