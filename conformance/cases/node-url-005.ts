// a program's own top-level URLSearchParams leaves the module's the global one
import { URL as U, URLSearchParams as P, format } from "node:url";

class URLSearchParams {
  size: number = -1;
}

console.log(new URLSearchParams().size);
const u = new U("http://a.test/?x=1&y=2");
console.log(u.searchParams.get("y"));
u.searchParams.append("z", "3");
console.log(u.href);
const p = new P("a=1&b=2");
p.set("a", "9");
console.log(p.toString(), p.size);
console.log(p instanceof URLSearchParams, p instanceof P);
console.log(U.name, P.name);
try {
  format(P as any);
} catch (e: any) {
  console.log(e.code, e.message);
}
// the injected class prints under the global name, typed and as any
console.log(P);
console.log(String(P));
console.log(p);
const pa: any = p;
console.log(pa as any);
// a class expression's own name is not the alias inside its body
const C = class P {
  static m() {
    return new P();
  }
};
console.log(C.m() instanceof C);
