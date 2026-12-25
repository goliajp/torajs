// a deleted function name or length reads the inherited one through every spelling
function g(a: number, b: number): number { return a + b; }
console.log(g.name, g.length);
console.log(delete (g as any).name, delete (g as any).length);
console.log(JSON.stringify(g.name), g.length, JSON.stringify((g as any).name), (g as any).length);
console.log(g);
const h: any = function h0(x: any) {};
console.log(Reflect.deleteProperty(h, "name"), JSON.stringify(h.name), Object.hasOwn(h, "name"));
const F: any = Function;
console.log(delete F.name, JSON.stringify(F.name));
