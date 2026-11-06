// a callee with optional parameters that reads `arguments` takes a
// spread call with the true count
function m(a?: number[] | null, b?: string): string {
  return arguments.length + ":" + (a === null ? "null" : a === undefined ? "undef" : "arr" + a.length) + ":" + b;
}
const xs: [number[], string] = [[1, 2], "s"];
console.log(m(...xs));
const ys: (number[] | null)[] = [null];
console.log(m(...ys));
const zs: number[][] = [];
console.log(m(...zs));

function n(a: number, b?: string): string {
  return arguments.length + ":" + a + ":" + b;
}
const ps: [number, string] = [1, "s"];
console.log(n(...ps));
const qs = [4, 5];
console.log(n(...(qs as [number])));

class C {
  m(f?: (() => number) | null, b?: string): string {
    return arguments.length + ":" + (f === null ? "null" : f === undefined ? "undef" : "fn" + f()) + ":" + b;
  }
}
const c = new C();
const cs: [() => number, string] = [() => 7, "s"];
console.log(c.m(...cs));
const ds: [null] = [null];
console.log(c.m(...ds));
