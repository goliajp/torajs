// a spread into the constructor, and an instance's own toString, which the init does not read
const xs: any[] = [{ a: "1" }, "ignored"];
console.log(new URLSearchParams(...xs).toString());
class Q extends URLSearchParams {}
const ys: any[] = [[["b", "2"]]];
console.log(new Q(...ys).toString());
const zs: string[] = ["c=3"];
console.log(new URLSearchParams(...zs).get("c"));
function* g() {
  yield { d: "4" };
}
console.log(new URLSearchParams(...g()).toString());
const p = new URLSearchParams("a=1&b=2");
const o: any = p;
o.toString = function (): string {
  return "zz";
};
const c = new URLSearchParams(p);
console.log(c.get("a"), c.get("b"), c.size);
