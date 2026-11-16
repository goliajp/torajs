// An empty array literal passed to a method that two unrelated classes
// both declare is allocated in the layout of the parameter it binds: for
// every element type, at every argument position, past a rest parameter,
// through an override below the receiver's static class, and stored into
// a field by the method.
type P = { a: number };

class A {
  xs: number[] = [];
  m(xs: number[]): number[] {
    xs.push(1.5);
    return xs;
  }
  s(xs: string[]): string[] {
    xs.push("a");
    return xs;
  }
  o(xs: P[]): P[] {
    xs.push({ a: 1 });
    return xs;
  }
  y(xs: any[]): any[] {
    xs.push(1);
    xs.push("a");
    return xs;
  }
  two(a: number[], b: string[]): number {
    a.push(1);
    b.push("s");
    console.log({ a, b });
    return a.length + b.length;
  }
  rest(xs: number[], ...r: number[]): number[] {
    xs.push(r.length);
    return xs;
  }
  keep(xs: number[]): void {
    this.xs = xs;
  }
}

class A2 extends A {
  m(xs: number[]): number[] {
    xs.push(3);
    return xs;
  }
}

class B {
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
  rest(xs: number[], ...r: number[]): number[] {
    return xs;
  }
  keep(xs: number[]): void {}
}

function pick(c: boolean): A {
  return c ? new A2() : new A();
}

function sum(xs: number[]): number {
  let s = 0;
  for (const x of xs) s += x;
  return s;
}

function show(): void {
  const r = new A().m([]);
  r.push(2);
  console.log({ v: r, s: sum(r), n: [r, [9]] });
  console.log(new A().m([]));
  console.log({ w: new B().m([]) });
  console.log(new A().s([]));
  const os = new A().o([]);
  console.log({ v: os, a: os[0].a + 1 });
  console.log(new A().y([]));
  console.log(new A().two([], []));
  console.log({ v: new A().rest([], 7, 8) });
  const a = new A();
  a.keep([]);
  a.xs.push(4);
  console.log({ v: a.xs });
  const x: A = pick(true);
  console.log({ v: x.m([]) });
  const y: A = pick(false);
  console.log({ v: y.m([]) });
}

show();
