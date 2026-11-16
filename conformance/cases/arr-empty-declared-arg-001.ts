// An empty array literal passed to a parameter of a declared array type,
// bare or as a field of an object literal argument, is allocated in the
// parameter's layout, through a direct call and through a function value.
type H = { xs: number[] };

function fill(xs: number[]): number[] {
  xs.push(1);
  return xs;
}

function fillH(h: H): H {
  h.xs.push(1);
  return h;
}

function fillS(ss: string[]): string[] {
  ss.push("s");
  return ss;
}

function direct(): void {
  console.log({ v: fill([]) });
  console.log(fillH({ xs: [] }));
  console.log(fillS([]));
}

function indirect(): void {
  const f: (xs: number[]) => number[] = fill;
  console.log({ v: f([]) });
  const g = fillH;
  console.log(g({ xs: [] }));
  const s = fillS;
  console.log(s([]));
}

function viaArrow(): void {
  const add = (xs: number[]): number[] => {
    xs.push(2);
    return xs;
  };
  console.log({ v: add([]) });
  const addH = (h: H): H => {
    h.xs.push(2);
    return h;
  };
  console.log(addH({ xs: [] }));
}

direct();
indirect();
viaArrow();
