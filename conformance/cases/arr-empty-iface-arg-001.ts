// An empty array literal passed through an interface method call is
// allocated in the layout of the parameter it binds, for every element
// type and at every argument position, whichever class or object literal
// implements the interface.
interface P {
  a: number;
}

interface I {
  m(xs: number[]): number[];
  s(xs: string[]): string[];
  o(xs: P[]): P[];
  y(xs: any[]): any[];
  two(a: number[], b: string[]): number;
  three(a: string[], b: number[], c: boolean[]): string;
  lit(p: { a: number; b: string }): string;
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
  o(xs: P[]): P[] {
    xs.push({ a: 1 });
    return xs;
  }
  y(xs: any[]): any[] {
    xs.push(1);
    xs.push("c");
    return xs;
  }
  two(a: number[], b: string[]): number {
    a.push(1.5);
    b.push("s");
    console.log({ a, b });
    return a.length + b.length;
  }
  three(a: string[], b: number[], c: boolean[]): string {
    a.push("x");
    b.push(0.25);
    c.push(true);
    return JSON.stringify([a, b, c]);
  }
  lit(p: { a: number; b: string }): string {
    return p.b + p.a;
  }
}

class D implements I {
  m(xs: number[]): number[] {
    xs.push(2);
    return xs;
  }
  s(xs: string[]): string[] {
    return xs;
  }
  o(xs: P[]): P[] {
    return xs;
  }
  y(xs: any[]): any[] {
    return xs;
  }
  two(a: number[], b: string[]): number {
    return 0;
  }
  three(a: string[], b: number[], c: boolean[]): string {
    return "";
  }
  lit(p: { a: number; b: string }): string {
    return "d";
  }
}

function mk(c: boolean): I {
  return c ? new C() : new D();
}

function sum(xs: number[]): number {
  let s = 0;
  for (const x of xs) s += x;
  return s;
}

function viaClasses(): void {
  const i: I = mk(true);
  const r = i.m([]);
  r.push(2.5);
  console.log({ v: r, s: sum(r), n: [r, [9]] });
  console.log(i.m([]));
  console.log(i.s([]));
  const os = i.o([]);
  console.log({ v: os, a: os[0].a + 1 });
  console.log(i.y([]));
  console.log(i.two([], []));
  console.log(i.three([], [], []));
  console.log(i.lit({ b: "x", a: 1 }));
  const j: I = mk(false);
  console.log({ w: j.m([]) });
}

interface J {
  m(xs: number[]): number[];
}

function viaLiteral(): void {
  const i: J = {
    m(xs: number[]): number[] {
      xs.push(5);
      return xs;
    },
  };
  console.log({ v: i.m([]) });
}

viaClasses();
viaLiteral();
