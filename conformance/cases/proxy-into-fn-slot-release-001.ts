// A Proxy over a function or a class object whose only owner is a
// function-typed slot (an element, a binding, a field) is released
// through that slot when it is replaced or goes out of scope.
type Fn = (x: number) => number;
function mk(k: number): any {
  return new Proxy((x: number) => x * k, {});
}
function viaArr(): number {
  const a: Fn[] = [];
  a.push(mk(2));
  a[0] = mk(3);
  return a[0](5);
}
function viaLet(): number {
  let g: Fn = mk(4);
  const r = g(1);
  g = mk(5);
  return r + g(1);
}
function viaField(): number {
  const o: { cb: Fn } = { cb: (x: number) => x };
  o.cb = mk(6);
  const r = o.cb(1);
  o.cb = mk(7);
  return r + o.cb(1);
}
function viaClass(): string {
  const a: Fn[] = [];
  a.push(class {} as any);
  a[0] = class {} as any;
  return typeof a[0];
}
for (let i = 0; i < 3; i++) console.log(viaArr(), viaLet(), viaField(), viaClass());
