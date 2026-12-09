class A { v = 0; __setter_x = 7; set x(n: number) { this.v = n; } }
const a = new A();
a.x = 3;
console.log(a.v, a.__setter_x);
