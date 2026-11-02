// a generic hierarchy's by-name dispatch counts only the written arguments
class Box<T> { constructor(public v: T) {} m(k: T, d?: number): T { console.log("B" + arguments.length); return k; } }
class Sub<T> extends Box<T> { m(k: T, d?: number): T { console.log("S" + arguments.length); return k; } }
const b: Box<any> = new Box<number>(1);
b.m(2);
const s: Box<any> = new Sub<string>("x");
s.m("y");
s.m("z", 3);
