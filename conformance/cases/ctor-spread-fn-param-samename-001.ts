// A spread into a constructor that reads `arguments`, with a
// function-typed parameter whose name a plain function also declares.
class Pt {
  x = 3;
}
class P {
  s: number;
  v: number;
  constructor(p: Pt, f: (n: number) => number, xs: number[]) {
    this.s = arguments.length;
    this.v = p.x + f(1) + xs.length;
  }
}
function z(f: (n: number) => number) {
  return f(2);
}
console.log(z((n: number) => n + 1));
const q = new P(...([new Pt(), (n: number) => n * 10, [4]] as [Pt, (n: number) => number, number[]]));
console.log(q.s, q.v);
