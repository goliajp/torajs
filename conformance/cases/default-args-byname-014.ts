// a built-in method sharing its name with two classes' methods gets the
// arguments as written: no class default reaches Map.prototype.set
class A { set(k: number, v = 5) { return v; } }
class B { set(k: number, v = 5) { return v; } }
const m = new Map();
m.set(1);
console.log(m.get(1), m.has(1));
console.log(new A().set(1), new B().set(2));
