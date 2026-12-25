// array mutators over a function and over an object that owns name and length keys
function f(a: number, b: number): number { return a + b; }
const g: any = f;
g[0] = "x";
g[1] = "y";
let threw = "";
try { Array.prototype.pop.call(g); } catch (e) { threw = (e as Error).name; }
console.log(threw, g.name, g.length);
const o: any = { 0: "a", 1: "b", length: 2, name: "obj" };
console.log(Array.prototype.shift.call(o), o.length, o.name, 1 in o);
Array.prototype.reverse.call(o);
console.log(o[0], o.name, o.length);
console.log(delete g.name, g.name === "", Object.hasOwn(g, "name"), g.length);
