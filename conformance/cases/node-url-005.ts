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
