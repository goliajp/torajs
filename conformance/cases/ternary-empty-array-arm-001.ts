// A conditional whose one operand is an empty array literal has the
// other operand's array type (§13.14 picks one operand; `[]` adds no
// element type). Each shape below runs with the condition true and
// false.
const T: boolean = process.argv.length > 0;
const F: boolean = process.argv.length > 99;

function nested(c: boolean): void {
  const a: string = "a" + (c ? "1" : "2");
  const r = c ? [[a]] : [[]];
  console.log(r.length, r[0].length, JSON.stringify(r));
  r[0].push("z");
  console.log(JSON.stringify(r));
}

function maybeUndef(c: boolean, xs: string[] | undefined): void {
  const r = c ? xs : [];
  console.log(r === undefined ? "u" : r.length + ":" + r.join("|"));
}

function maybeNull(c: boolean, xs: string[] | null): void {
  const r = c ? xs : [];
  console.log(r === null ? "null" : r.length + ":" + r.join("|"));
}

const grow = (xs: any[]): number => {
  xs.push(1);
  return xs.length;
};
function intoAnyParam(c: boolean): void {
  const a: string = "a" + (c ? "1" : "2");
  console.log(grow(c ? [a] : []));
}

function castArm(c: boolean): void {
  const a: string = "a" + (c ? "1" : "2");
  const r = c ? [a] : ([] as string[]);
  r.push("z");
  console.log(r.length, r[r.length - 1]);
}

function plain(c: boolean): void {
  const a: string = "a" + (c ? "1" : "2");
  const r = c ? [a] : [];
  r.push("z");
  console.log(r.length, r.join("|"), typeof r[0]);
}

function split(s: string): void {
  const p = s ? s.split(",") : [];
  p.push("x");
  const q = !s ? [] : s.split(",");
  q.push("y");
  console.log(p.join("|"), q.join("|"));
}

function deeper(c: boolean, d: boolean): void {
  const a: string = "a" + (c ? "1" : "2");
  const r = c ? (d ? [] : [a]) : [];
  r.push("z");
  console.log(r.length, r.join("|"));
}

function field(c: boolean): void {
  class Box {
    items: number[] = [7];
  }
  const b = new Box();
  b.items = c ? [b.items.length + 1] : [];
  b.items.push(3);
  console.log(b.items.join("|"));
}

for (const c of [T, F]) {
  nested(c);
  maybeUndef(c, ["a"]);
  maybeUndef(c, undefined);
  maybeNull(c, ["b"]);
  maybeNull(c, null);
  intoAnyParam(c);
  castArm(c);
  plain(c);
  split(c ? "a,b" : "");
  deeper(c, T);
  deeper(c, F);
  field(c);
}
