// a `number` / `string` / `boolean` binding initialized with a property
// that a call's answer holds as `any` binds the value as it is, as it
// does for the same property read off a binding: the annotation
// converts nothing
class C {
  x: any = "s";
  y: any = 5;
}
function mk(): C {
  return new C();
}
const n: number = new C().x;
console.log(n, typeof n);
const m: number = mk().x;
console.log(m, typeof m, m + 1);
const t: string = mk().y;
console.log(t, typeof t, t + 1);
const b: boolean = mk().x;
console.log(b, typeof b, b ? "yes" : "no");
const c = new C();
const viaBinding: number = c.x;
console.log(viaBinding, typeof viaBinding);
const parsed: number = JSON.parse('{"v": 3}').v;
console.log(parsed, typeof parsed, parsed * 2);
