// an `any` value (here the `||` / `??` join of a nullable Map with
// `undefined`) and a plain `undefined` reaching a Map / Set / Date /
// RegExp slot: a binding, an assignment, a return, an argument, a
// field and a literal member all keep `undefined` as undefined
const far = process.argv.length > 99;
function mk(): Map<string, number> | undefined {
  return far ? new Map<string, number>() : undefined;
}
const g = mk();
console.log("ret", g === undefined, typeof g);
const x1: Map<string, number> | undefined = g || undefined;
console.log("or", x1 === undefined, typeof x1);
const x2: Map<string, number> | undefined = g ?? undefined;
console.log("nullish", x2 === undefined, typeof x2);
const x3: Map<string, number> | undefined = g && g;
console.log("and", x3 === undefined, typeof x3);
const x4: Map<string, number> | undefined = (far && new Map<string, number>()) || undefined;
console.log("and-or", x4 === undefined, typeof x4);

let a: Map<string, number> | undefined = new Map<string, number>();
a = undefined;
console.log("assign-undef", a === undefined, typeof a);
let e: Date | undefined;
if (far) e = new Date(0);
else e = undefined;
console.log("date-ifelse", e === undefined, typeof e);
let f: number[] | undefined;
if (far) f = [1];
else f = undefined;
console.log("arr-ifelse", f === undefined, typeof f);
let st = "x" as string | undefined;
st = undefined;
console.log("str-assign", st === undefined, typeof st);
let b: Map<string, number> | undefined = new Map<string, number>();
b = g || undefined;
console.log("assign-or", b === undefined, typeof b);
b = g ?? undefined;
console.log("assign-nullish", b === undefined, typeof b);

function r1(): Map<string, number> | undefined {
  return g || undefined;
}
const c = r1();
console.log("ret-or", c === undefined, typeof c);
function take(q: Map<string, number> | undefined): string {
  return q === undefined ? "u" : "m";
}
console.log("arg-or", take(g || undefined), take(g ?? undefined));

class Holder {
  m: Map<string, number> | undefined = new Map<string, number>();
}
const h = new Holder();
h.m = g || undefined;
console.log("field-or", h.m === undefined, typeof h.m);
h.m = far ? new Map<string, number>() : undefined;
console.log("field-tern", h.m === undefined, typeof h.m);
h.m = undefined;
console.log("field-undef", h.m === undefined, typeof h.m);

type Box = { m: Map<string, number> | undefined };
const l1: Box = { m: undefined };
console.log("lit-undef", l1.m === undefined, typeof l1.m);
const l2: Box = { m: g };
console.log("lit-g", l2.m === undefined, typeof l2.m);
const t: any = g;
const l3: Box = { m: t };
console.log("lit-any", l3.m === undefined, typeof l3.m);
const l4: Box = { m: g ?? undefined };
console.log("lit-nullish", l4.m === undefined, typeof l4.m);
const l5: Box = { m: far ? new Map<string, number>() : undefined };
console.log("lit-tern", l5.m === undefined, typeof l5.m);

function ms(): Set<string> | undefined {
  return far ? new Set<string>() : undefined;
}
function md(): Date | undefined {
  return far ? new Date(0) : undefined;
}
function mr(): RegExp | undefined {
  return far ? /x/ : undefined;
}
const s: Set<string> | undefined = ms() || undefined;
const d: Date | undefined = md() ?? undefined;
const r: RegExp | undefined = mr() || undefined;
console.log("set/date/re", s === undefined, d === undefined, r === undefined);
const live = new Map<string, number>([["z", 2.5]]);
const lv: Map<string, number> | undefined = live || undefined;
console.log("live-or", lv === undefined, lv ? lv.get("z") : -1);
const hn: Map<string, number> | null = g || null;
console.log("or-null", hn === null, hn === undefined);
