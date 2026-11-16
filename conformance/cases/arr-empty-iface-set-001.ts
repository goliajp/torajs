// An empty array literal assigned to an interface field `i.xs = []` is
// allocated in the field's layout when the implementing classes keep the
// field at different offsets, in a function and at top level.
interface I {
  xs: number[];
  ss: string[];
}

class C implements I {
  a: string = "q";
  b: number = 7;
  xs: number[] = [0];
  ss: string[] = ["c"];
}

class D implements I {
  ss: string[] = ["d"];
  xs: number[] = [9];
  c: string = "r";
}

function mk(c: boolean): I {
  return c ? new C() : new D();
}

function show(): void {
  const i: I = mk(true);
  i.xs = [];
  i.xs.push(1.5);
  i.ss = [];
  i.ss.push("s");
  console.log({ v: i.xs, s: i.ss });
  const j: I = mk(false);
  j.xs = [];
  j.xs.push(2);
  console.log({ w: j.xs });
}

show();

const k: I = mk(false);
k.xs = [];
k.xs.push(3.5);
k.ss = [];
k.ss.push("t");
console.log({ v: k.xs, s: k.ss });
