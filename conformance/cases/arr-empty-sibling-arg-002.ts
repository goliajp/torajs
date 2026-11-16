// An empty array literal passed to a method that two unrelated classes
// both declare is allocated in the layout of the parameter it binds, with
// the calls at top level; a method that reads `arguments` is unchanged.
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
  count(a: number[], b: string[]): number {
    a.push(1);
    b.push("s");
    console.log({ a, b });
    return arguments.length;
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
  two(a: number[], b: string[]): number {
    return 0;
  }
  rest(xs: number[], ...r: number[]): number[] {
    return xs;
  }
  keep(xs: number[]): void {}
  count(a: number[], b: string[]): number {
    return arguments.length;
  }
}

function pick(c: boolean): A {
  return c ? new A2() : new A();
}

const r = new A().m([]);
r.push(2);
console.log({ v: r, n: [r, [9]] });
console.log({ w: new B().m([]) });
console.log(new A().s([]));
const os = new A().o([]);
console.log({ v: os, a: os[0].a + 1 });
console.log(new A().two([], []));
console.log({ v: new A().rest([], 7, 8) });
const a = new A();
a.keep([]);
a.xs.push(4);
console.log({ v: a.xs });
const x: A = pick(true);
console.log({ v: x.m([]) });
console.log(new A().count([], []));
