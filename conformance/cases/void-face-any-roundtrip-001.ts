// A closure literal handed to a `=> void` parameter reaches `any` or
// `unknown`, and comes back under a face that reads its return. Each
// call answers the value the closure returns.
function viaUnknownCast(cb: () => void) {
  const g = cb as unknown as () => number[];
  console.log(g());
  console.log(g().length);
}
viaUnknownCast(() => [1, 2]);

function viaAnyCast(cb: () => void) {
  const g = cb as any as () => number[];
  console.log(g());
  console.log((cb as any as () => number[])());
  const a: any = cb;
  console.log((a as () => number[])());
}
viaAnyCast(() => [3, 4]);

function viaAnyArray(cb: () => void) {
  const a: any[] = [cb];
  const g: () => number[] = a[0];
  console.log(g());
}
viaAnyArray(() => [5, 6]);

function takesValued(g: () => number[]) {
  console.log(g());
}
function viaAnyArg(cb: () => void) {
  const a: any = cb;
  takesValued(a as any);
}
viaAnyArg(() => [7, 8]);

function viaField(cb: () => void) {
  const a: any = cb;
  const o: { f: () => number[] } = { f: a };
  console.log(o.f());
}
viaField(() => [9]);

function viaReturn(cb: () => void) {
  const a: any = cb;
  const get = (): (() => number[]) => a;
  console.log(get()());
}
viaReturn(() => [10]);

function app<R>(g: () => R): R {
  return g();
}
function viaGeneric(cb: () => void) {
  const a: any = cb;
  console.log(app(a));
}
viaGeneric(() => [11]);

function viaMap(cb: () => void) {
  const m = new Map<string, any>();
  m.set("k", cb);
  const g: () => number[] = m.get("k");
  console.log(g());
}
viaMap(() => [12]);

function viaPush(cb: () => void) {
  const a: any = cb;
  const fs: Array<() => number[]> = [];
  fs.push(a);
  console.log(fs[0]());
}
viaPush(() => [13]);

function forms(g: () => number[]) {
  console.log((0, g)());
  console.log((g || g)());
  console.log(g!());
  console.log([g][0]());
  console.log(g.call(null));
  console.log(g.apply(null, []));
  console.log(g.bind(null)());
  console.log((() => g())());
}
function viaForms(cb: () => void) {
  const a: any = cb;
  forms(a);
}
viaForms(() => [14]);
