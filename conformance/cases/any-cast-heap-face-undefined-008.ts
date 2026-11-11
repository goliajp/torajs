// an assertion out of `any` keeps the undefined it holds through an
// exported top-level binding, a closure that captures the binding, and a
// `??` whose two sides have different types (the join is their union)
const u: any = undefined;
export const m = u as Map<string, number>;
function exported(): string {
  return `${m === undefined} ${typeof m}`;
}
console.log(exported(), typeof m);

const cs = u as Set<number>;
const picked = cs ?? "s";
function joined(): string | Set<number> {
  return cs ?? "s";
}
function pickedType(): string {
  return typeof picked;
}
console.log(pickedType(), typeof joined(), picked);

function captured(): string {
  const k = (undefined as any) as Map<string, number>;
  return (() => `${typeof k} ${k === undefined}`)();
}
console.log(captured());

interface Foo {
  v: number;
}
const xs: Foo[] = [{ v: 1 }];
const d: Foo = { v: 9 };
const past = xs[3] ?? d;
const hit = xs[0] ?? null;
const other = xs[5] ?? { v: 2, w: 3 };
function elems(): string {
  return `${past.v} ${hit === null} ${typeof other}`;
}
console.log(elems(), other.v);
