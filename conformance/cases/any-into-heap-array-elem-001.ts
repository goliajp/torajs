// an `any` value placed into an array literal annotated with a heap
// element type is stored as it is, with no conversion and no check
const KEEP = { y: 1 };
const S = Symbol("s");
function others(): any[] {
  return [undefined, null, 5, "ab", new Map<string, number>([["k", 1]]), new Set<number>([2])];
}
function show(tag: string, xs: any[], a: any): void {
  console.log(tag, xs.length, typeof xs[0], xs[0] === a);
}
function bigintBody(a: any): void {
  const xs: bigint[] = [a];
  show("bigint lit", xs, a);
  const h: bigint = a;
  const ys: bigint[] = [h];
  show("bigint held", ys, a);
  const src: any = [a];
  const zs: bigint[] = [...src];
  show("bigint spread", zs, a);
  for (const v of xs) console.log("bigint for-of", typeof v, v === a);
}
for (const a of others()) bigintBody(a);
bigintBody(10n);
function mapBody(a: any): void {
  const xs: Map<string, number>[] = [a];
  show("map lit", xs, a);
  const h: Map<string, number> = a;
  const ys: Map<string, number>[] = [h];
  show("map held", ys, a);
  const src: any = [a];
  const zs: Map<string, number>[] = [...src];
  show("map spread", zs, a);
  for (const v of xs) console.log("map for-of", typeof v, v === a);
}
for (const a of others()) mapBody(a);
mapBody(new Map<string, number>([["k", 1]]));
function setBody(a: any): void {
  const xs: Set<number>[] = [a];
  show("set lit", xs, a);
  const h: Set<number> = a;
  const ys: Set<number>[] = [h];
  show("set held", ys, a);
  const src: any = [a];
  const zs: Set<number>[] = [...src];
  show("set spread", zs, a);
  for (const v of xs) console.log("set for-of", typeof v, v === a);
}
for (const a of others()) setBody(a);
setBody(new Set<number>([1]));
function wmapBody(a: any): void {
  const xs: WeakMap<object, number>[] = [a];
  show("wmap lit", xs, a);
  const h: WeakMap<object, number> = a;
  const ys: WeakMap<object, number>[] = [h];
  show("wmap held", ys, a);
  const src: any = [a];
  const zs: WeakMap<object, number>[] = [...src];
  show("wmap spread", zs, a);
  for (const v of xs) console.log("wmap for-of", typeof v, v === a);
}
for (const a of others()) wmapBody(a);
wmapBody(new WeakMap<object, number>());
function wsetBody(a: any): void {
  const xs: WeakSet<object>[] = [a];
  show("wset lit", xs, a);
  const h: WeakSet<object> = a;
  const ys: WeakSet<object>[] = [h];
  show("wset held", ys, a);
  const src: any = [a];
  const zs: WeakSet<object>[] = [...src];
  show("wset spread", zs, a);
  for (const v of xs) console.log("wset for-of", typeof v, v === a);
}
for (const a of others()) wsetBody(a);
wsetBody(new WeakSet<object>());
function wrefBody(a: any): void {
  const xs: WeakRef<object>[] = [a];
  show("wref lit", xs, a);
  const h: WeakRef<object> = a;
  const ys: WeakRef<object>[] = [h];
  show("wref held", ys, a);
  const src: any = [a];
  const zs: WeakRef<object>[] = [...src];
  show("wref spread", zs, a);
  for (const v of xs) console.log("wref for-of", typeof v, v === a);
}
for (const a of others()) wrefBody(a);
wrefBody(new WeakRef<object>(KEEP));
function dateBody(a: any): void {
  const xs: Date[] = [a];
  show("date lit", xs, a);
  const h: Date = a;
  const ys: Date[] = [h];
  show("date held", ys, a);
  const src: any = [a];
  const zs: Date[] = [...src];
  show("date spread", zs, a);
  for (const v of xs) console.log("date for-of", typeof v, v === a);
}
for (const a of others()) dateBody(a);
dateBody(new Date(0));
function reBody(a: any): void {
  const xs: RegExp[] = [a];
  show("re lit", xs, a);
  const h: RegExp = a;
  const ys: RegExp[] = [h];
  show("re held", ys, a);
  const src: any = [a];
  const zs: RegExp[] = [...src];
  show("re spread", zs, a);
  for (const v of xs) console.log("re for-of", typeof v, v === a);
}
for (const a of others()) reBody(a);
reBody(/x/);
function promBody(a: any): void {
  const xs: Promise<number>[] = [a];
  show("prom lit", xs, a);
  const h: Promise<number> = a;
  const ys: Promise<number>[] = [h];
  show("prom held", ys, a);
  const src: any = [a];
  const zs: Promise<number>[] = [...src];
  show("prom spread", zs, a);
  for (const v of xs) console.log("prom for-of", typeof v, v === a);
}
for (const a of others()) promBody(a);
promBody(Promise.resolve(1));
function symBody(a: any): void {
  const xs: symbol[] = [a];
  show("sym lit", xs, a);
  const h: symbol = a;
  const ys: symbol[] = [h];
  show("sym held", ys, a);
  const src: any = [a];
  const zs: symbol[] = [...src];
  show("sym spread", zs, a);
  for (const v of xs) console.log("sym for-of", typeof v, v === a);
}
for (const a of others()) symBody(a);
symBody(S);
function respBody(a: any): void {
  const xs: Response[] = [a];
  show("resp lit", xs, a);
  const h: Response = a;
  const ys: Response[] = [h];
  show("resp held", ys, a);
  const src: any = [a];
  const zs: Response[] = [...src];
  show("resp spread", zs, a);
  for (const v of xs) console.log("resp for-of", typeof v, v === a);
}
for (const a of others()) respBody(a);
respBody(new Response("hi"));
const top_bigint: any = undefined;
const top_bigint_xs: bigint[] = [top_bigint];
show("bigint top lit", top_bigint_xs, top_bigint);
const top_bigint_h: bigint = top_bigint;
const top_bigint_ys: bigint[] = [top_bigint_h];
show("bigint top held", top_bigint_ys, top_bigint);
function bigintLate(): void {
  show("bigint fn reads top", top_bigint_ys, top_bigint);
}
bigintLate();
const top_map: any = null;
const top_map_xs: Map<string, number>[] = [top_map];
show("map top lit", top_map_xs, top_map);
const top_map_h: Map<string, number> = top_map;
const top_map_ys: Map<string, number>[] = [top_map_h];
show("map top held", top_map_ys, top_map);
function mapLate(): void {
  show("map fn reads top", top_map_ys, top_map);
}
mapLate();
const top_set: any = 5;
const top_set_xs: Set<number>[] = [top_set];
show("set top lit", top_set_xs, top_set);
const top_set_h: Set<number> = top_set;
const top_set_ys: Set<number>[] = [top_set_h];
show("set top held", top_set_ys, top_set);
function setLate(): void {
  show("set fn reads top", top_set_ys, top_set);
}
setLate();
const top_wmap: any = "ab";
const top_wmap_xs: WeakMap<object, number>[] = [top_wmap];
show("wmap top lit", top_wmap_xs, top_wmap);
const top_wmap_h: WeakMap<object, number> = top_wmap;
const top_wmap_ys: WeakMap<object, number>[] = [top_wmap_h];
show("wmap top held", top_wmap_ys, top_wmap);
function wmapLate(): void {
  show("wmap fn reads top", top_wmap_ys, top_wmap);
}
wmapLate();
const top_wset: any = new Set<number>([3]);
const top_wset_xs: WeakSet<object>[] = [top_wset];
show("wset top lit", top_wset_xs, top_wset);
const top_wset_h: WeakSet<object> = top_wset;
const top_wset_ys: WeakSet<object>[] = [top_wset_h];
show("wset top held", top_wset_ys, top_wset);
function wsetLate(): void {
  show("wset fn reads top", top_wset_ys, top_wset);
}
wsetLate();
const top_wref: any = undefined;
const top_wref_xs: WeakRef<object>[] = [top_wref];
show("wref top lit", top_wref_xs, top_wref);
const top_wref_h: WeakRef<object> = top_wref;
const top_wref_ys: WeakRef<object>[] = [top_wref_h];
show("wref top held", top_wref_ys, top_wref);
function wrefLate(): void {
  show("wref fn reads top", top_wref_ys, top_wref);
}
wrefLate();
const top_date: any = null;
const top_date_xs: Date[] = [top_date];
show("date top lit", top_date_xs, top_date);
const top_date_h: Date = top_date;
const top_date_ys: Date[] = [top_date_h];
show("date top held", top_date_ys, top_date);
function dateLate(): void {
  show("date fn reads top", top_date_ys, top_date);
}
dateLate();
const top_re: any = 5;
const top_re_xs: RegExp[] = [top_re];
show("re top lit", top_re_xs, top_re);
const top_re_h: RegExp = top_re;
const top_re_ys: RegExp[] = [top_re_h];
show("re top held", top_re_ys, top_re);
function reLate(): void {
  show("re fn reads top", top_re_ys, top_re);
}
reLate();
const top_prom: any = "ab";
const top_prom_xs: Promise<number>[] = [top_prom];
show("prom top lit", top_prom_xs, top_prom);
const top_prom_h: Promise<number> = top_prom;
const top_prom_ys: Promise<number>[] = [top_prom_h];
show("prom top held", top_prom_ys, top_prom);
function promLate(): void {
  show("prom fn reads top", top_prom_ys, top_prom);
}
promLate();
const top_sym: any = new Set<number>([3]);
const top_sym_xs: symbol[] = [top_sym];
show("sym top lit", top_sym_xs, top_sym);
const top_sym_h: symbol = top_sym;
const top_sym_ys: symbol[] = [top_sym_h];
show("sym top held", top_sym_ys, top_sym);
function symLate(): void {
  show("sym fn reads top", top_sym_ys, top_sym);
}
symLate();
const top_resp: any = undefined;
const top_resp_xs: Response[] = [top_resp];
show("resp top lit", top_resp_xs, top_resp);
const top_resp_h: Response = top_resp;
const top_resp_ys: Response[] = [top_resp_h];
show("resp top held", top_resp_ys, top_resp);
function respLate(): void {
  show("resp fn reads top", top_resp_ys, top_resp);
}
respLate();
const ps: Promise<void>[] = [new Promise<void>((r) => r())];
console.log("made promise", ps.length, ps[0] instanceof Promise);
