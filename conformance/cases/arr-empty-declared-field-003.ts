// An empty array literal in an object literal's field of a declared
// string[], object-array, closure-array or any[] type is allocated in
// that field's own layout; each case stores into it through the field.
type S = { n: number; ss: string[] };
type Q = { id: number };
type R = { ps: Q[] };
type C = { cbs: (() => number)[] };
type A = { vs: any[] };

function strField(): void {
  const x: S = { n: 1, ss: [] };
  x.ss.push("a");
  x.ss.push("b");
  console.log(x.ss.join(","), x.ss.length, x);
}

function objField(): void {
  const x: R = { ps: [] };
  x.ps.push({ id: 3 });
  console.log(x.ps[0].id, x.ps.length, x);
}

function closureField(): void {
  const x: C = { cbs: [] };
  x.cbs.push(() => 4);
  console.log(x.cbs[0](), x.cbs.length);
}

function anyField(): void {
  const x: A = { vs: [] };
  x.vs.push("a");
  x.vs.push(2);
  console.log(x);
}

function takeS(x: S): S {
  x.ss.push("c");
  return x;
}

function mkR(): R {
  return { ps: [] };
}

function strArg(): void {
  console.log(takeS({ n: 2, ss: [] }));
}

function objReturned(): void {
  const r = mkR();
  r.ps.push({ id: 7 });
  console.log(r);
}

function strReassigned(): void {
  let x: S = { n: 1, ss: ["z"] };
  x = { n: 2, ss: [] };
  x.ss.push("y");
  console.log(x);
}

function anyNested(): void {
  const o: { a: A } = { a: { vs: [] } };
  o.a.vs.push(true);
  console.log(o);
}

strField();
objField();
closureField();
anyField();
strArg();
objReturned();
strReassigned();
anyNested();
