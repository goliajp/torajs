// instanceof against the Proxy constructor value: it has no prototype object
const P: any = Proxy;
const o: any = {};
function ask(x: any): string {
  try {
    return String(x instanceof P);
  } catch (e) {
    return (e as any).name;
  }
}
console.log(ask(o), ask([]), ask(function () {}));
console.log(ask(1), ask("s"), ask(undefined), ask(null), ask(true));
class C {}
const K: any = C;
console.log(new C() instanceof K, o instanceof K);
