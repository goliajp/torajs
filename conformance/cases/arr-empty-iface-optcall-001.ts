// An empty array literal passed through an optional interface method call
// `i.m?.([])` is allocated in the layout of the parameter it binds, in a
// function and at top level.
interface I {
  m?(xs: number[]): number[];
  s?(xs: string[]): string[];
  two?(a: number[], b: string[]): number;
}

class C implements I {
  m(xs: number[]): number[] {
    xs.push(1);
    return xs;
  }
  s(xs: string[]): string[] {
    xs.push("c");
    return xs;
  }
  two(a: number[], b: string[]): number {
    a.push(1.5);
    b.push("s");
    console.log({ a, b });
    return a.length + b.length;
  }
}

class D implements I {}

function mk(c: boolean): I {
  return c ? new C() : new D();
}

function show(): void {
  const i: I = mk(true);
  console.log({ v: i.m?.([]) });
  console.log({ v: i.s?.([]) });
  console.log(i.two?.([], []));
  const j: I = mk(false);
  console.log({ w: j.m?.([]) });
}

show();

const k: I = mk(true);
console.log({ v: k.m?.([]) });
console.log({ v: k.s?.([]) });
console.log(k.two?.([], []));
