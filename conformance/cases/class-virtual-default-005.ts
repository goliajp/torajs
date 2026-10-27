// A generic hierarchy whose override declares its own defaults: the
// call through the base binds the callee's default, for a number, a
// boolean and a string position, and an explicit undefined fires it.
class C<T> {
  t(v: T, x: number = 6, on: boolean = false): string {
    return "C" + v + x + on;
  }
  u(v: T, s: string = "a"): string {
    return "C" + v + s;
  }
}
class D<T> extends C<T> {
  t(v: T, x: number = 13, on: boolean = true): string {
    return "D" + v + x + on;
  }
  u(v: T, s: string = "b"): string {
    return "D" + v + s;
  }
}
const bs: C<number>[] = [new C<number>(), new D<number>()];
for (const b of bs) {
  console.log(b.t(1), b.t(1, 2), b.t(1, 2, false), b.t(1, undefined, false));
  console.log(b.u(0), b.u(0, "z"), b.u(0, undefined));
}
