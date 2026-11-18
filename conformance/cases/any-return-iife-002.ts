// Immediately called closures that capture, take arguments or sit in a
// method hand back what they return as it is.
const o: any = JSON.parse('{"q":0,"s":"x"}');
class W {
  n = 3;
  m(): string {
    const k = "s";
    return typeof ((): string => o[k] + this.n)() + typeof ((): number => o.q)();
  }
  z(): string {
    return typeof ((): number => o.missing)();
  }
}
function cap(x: any): string {
  const y = x;
  return typeof ((): string => y.z)();
}
const w = new W();
console.log(w.m(), w.z(), cap(o));
console.log(typeof ((a: any, b: number): number => a.t)(o, 2));
