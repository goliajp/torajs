// The miss of an optional call answers undefined for every element type,
// including integer, any and boolean arrays, and a call that returns
// nothing (`forEach`) answers undefined rather than a number.
function show(tag: string, v: unknown): void {
  console.log(tag, String(v), typeof v, v === undefined);
}
const f: number[] = [1.5, 2.5];
const i: number[] = [1, 2];
const s: string[] = ["a", "b"];
const o: { v: number }[] = [{ v: 1 }];
const b: boolean[] = [true, false];
const a: any[] = [1, "x"];
show("f64-miss", f?.at(7));
show("f64-hit", f?.at(1));
show("i64-miss", i?.at(7));
show("i64-hit", i?.at(0));
show("str-miss", s?.at(7));
show("str-hit", s?.at(1));
show("obj-miss", o?.at(7));
show("obj-hit", o?.at(0)?.v);
show("bool-miss", b?.at(7));
show("bool-hit", b?.at(1));
show("any-miss", a?.at(7));
show("any-hit", a?.at(1));
let seen = 0;
show("foreach", i?.forEach((x) => { seen += x; }));
console.log("seen", seen);
function pick(k: number): number[] | undefined {
  return k > 0 ? [1.5] : undefined;
}
const n = process.argv.length > 99 ? 1 : 0;
show("base-undef", pick(n)?.at(0));
show("base-ok", pick(1)?.at(0));
