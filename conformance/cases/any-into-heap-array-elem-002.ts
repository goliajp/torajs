// an `any` value asserted to a heap type and placed into an array
// literal of that element type is stored as it is
const KEEP = { y: 1 };
const S = Symbol("s");
function others(): any[] {
  return [undefined, null, 5, "ab", new Map<string, number>([["k", 1]]), new Set<number>([2])];
}
function show(tag: string, xs: any[], a: any): void {
  console.log(tag, xs.length, typeof xs[0], xs[0] === a);
}
function bigintBody(a: any): void {
  const m = a as bigint;
  const ys: bigint[] = [m];
  show("bigint litm", ys, a);
  const zs: bigint[] = [a as bigint];
  show("bigint lit-as", zs, a);
}
for (const a of others()) bigintBody(a);
bigintBody(10n);
function mapBody(a: any): void {
  const m = a as Map<string, number>;
  const ys: Map<string, number>[] = [m];
  show("map litm", ys, a);
  const zs: Map<string, number>[] = [a as Map<string, number>];
  show("map lit-as", zs, a);
}
for (const a of others()) mapBody(a);
mapBody(new Map<string, number>([["k", 1]]));
function setBody(a: any): void {
  const m = a as Set<number>;
  const ys: Set<number>[] = [m];
  show("set litm", ys, a);
  const zs: Set<number>[] = [a as Set<number>];
  show("set lit-as", zs, a);
}
for (const a of others()) setBody(a);
setBody(new Set<number>([1]));
function wmapBody(a: any): void {
  const m = a as WeakMap<object, number>;
  const ys: WeakMap<object, number>[] = [m];
  show("wmap litm", ys, a);
  const zs: WeakMap<object, number>[] = [a as WeakMap<object, number>];
  show("wmap lit-as", zs, a);
}
for (const a of others()) wmapBody(a);
wmapBody(new WeakMap<object, number>());
function wsetBody(a: any): void {
  const m = a as WeakSet<object>;
  const ys: WeakSet<object>[] = [m];
  show("wset litm", ys, a);
  const zs: WeakSet<object>[] = [a as WeakSet<object>];
  show("wset lit-as", zs, a);
}
for (const a of others()) wsetBody(a);
wsetBody(new WeakSet<object>());
function wrefBody(a: any): void {
  const m = a as WeakRef<object>;
  const ys: WeakRef<object>[] = [m];
  show("wref litm", ys, a);
  const zs: WeakRef<object>[] = [a as WeakRef<object>];
  show("wref lit-as", zs, a);
}
for (const a of others()) wrefBody(a);
wrefBody(new WeakRef<object>(KEEP));
function dateBody(a: any): void {
  const m = a as Date;
  const ys: Date[] = [m];
  show("date litm", ys, a);
  const zs: Date[] = [a as Date];
  show("date lit-as", zs, a);
}
for (const a of others()) dateBody(a);
dateBody(new Date(0));
function reBody(a: any): void {
  const m = a as RegExp;
  const ys: RegExp[] = [m];
  show("re litm", ys, a);
  const zs: RegExp[] = [a as RegExp];
  show("re lit-as", zs, a);
}
for (const a of others()) reBody(a);
reBody(/x/);
function promBody(a: any): void {
  const m = a as Promise<number>;
  const ys: Promise<number>[] = [m];
  show("prom litm", ys, a);
  const zs: Promise<number>[] = [a as Promise<number>];
  show("prom lit-as", zs, a);
}
for (const a of others()) promBody(a);
promBody(Promise.resolve(1));
function symBody(a: any): void {
  const m = a as symbol;
  const ys: symbol[] = [m];
  show("sym litm", ys, a);
  const zs: symbol[] = [a as symbol];
  show("sym lit-as", zs, a);
}
for (const a of others()) symBody(a);
symBody(S);
function respBody(a: any): void {
  const m = a as Response;
  const ys: Response[] = [m];
  show("resp litm", ys, a);
  const zs: Response[] = [a as Response];
  show("resp lit-as", zs, a);
}
for (const a of others()) respBody(a);
respBody(new Response("hi"));
const top_bigint: any = undefined;
const top_bigint_m = top_bigint as bigint;
const top_bigint_ys: bigint[] = [top_bigint_m];
show("bigint top litm", top_bigint_ys, top_bigint);
function bigintLate(): void {
  show("bigint fn reads top", top_bigint_ys, top_bigint);
}
bigintLate();
const top_map: any = null;
const top_map_m = top_map as Map<string, number>;
const top_map_ys: Map<string, number>[] = [top_map_m];
show("map top litm", top_map_ys, top_map);
function mapLate(): void {
  show("map fn reads top", top_map_ys, top_map);
}
mapLate();
const top_set: any = 5;
const top_set_m = top_set as Set<number>;
const top_set_ys: Set<number>[] = [top_set_m];
show("set top litm", top_set_ys, top_set);
function setLate(): void {
  show("set fn reads top", top_set_ys, top_set);
}
setLate();
const top_wmap: any = "ab";
const top_wmap_m = top_wmap as WeakMap<object, number>;
const top_wmap_ys: WeakMap<object, number>[] = [top_wmap_m];
show("wmap top litm", top_wmap_ys, top_wmap);
function wmapLate(): void {
  show("wmap fn reads top", top_wmap_ys, top_wmap);
}
wmapLate();
const top_wset: any = new Set<number>([3]);
const top_wset_m = top_wset as WeakSet<object>;
const top_wset_ys: WeakSet<object>[] = [top_wset_m];
show("wset top litm", top_wset_ys, top_wset);
function wsetLate(): void {
  show("wset fn reads top", top_wset_ys, top_wset);
}
wsetLate();
const top_wref: any = undefined;
const top_wref_m = top_wref as WeakRef<object>;
const top_wref_ys: WeakRef<object>[] = [top_wref_m];
show("wref top litm", top_wref_ys, top_wref);
function wrefLate(): void {
  show("wref fn reads top", top_wref_ys, top_wref);
}
wrefLate();
const top_date: any = null;
const top_date_m = top_date as Date;
const top_date_ys: Date[] = [top_date_m];
show("date top litm", top_date_ys, top_date);
function dateLate(): void {
  show("date fn reads top", top_date_ys, top_date);
}
dateLate();
const top_re: any = 5;
const top_re_m = top_re as RegExp;
const top_re_ys: RegExp[] = [top_re_m];
show("re top litm", top_re_ys, top_re);
function reLate(): void {
  show("re fn reads top", top_re_ys, top_re);
}
reLate();
const top_prom: any = "ab";
const top_prom_m = top_prom as Promise<number>;
const top_prom_ys: Promise<number>[] = [top_prom_m];
show("prom top litm", top_prom_ys, top_prom);
function promLate(): void {
  show("prom fn reads top", top_prom_ys, top_prom);
}
promLate();
const top_sym: any = new Set<number>([3]);
const top_sym_m = top_sym as symbol;
const top_sym_ys: symbol[] = [top_sym_m];
show("sym top litm", top_sym_ys, top_sym);
function symLate(): void {
  show("sym fn reads top", top_sym_ys, top_sym);
}
symLate();
const top_resp: any = undefined;
const top_resp_m = top_resp as Response;
const top_resp_ys: Response[] = [top_resp_m];
show("resp top litm", top_resp_ys, top_resp);
function respLate(): void {
  show("resp fn reads top", top_resp_ys, top_resp);
}
respLate();
