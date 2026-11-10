// classes imported from the url module under another name print as the
// global ones do, typed and through `any`, alone and inside other values
import { URL as U, URLSearchParams as P } from "node:url";

console.log(U, P);
const p = new P("a=1&b=two");
console.log(p);
const pa: any = new P("x=%20y");
console.log(pa);
console.log([p], { p });

const u = new U("http://user@a.test:8080/p?q=1#h");
console.log(u.href, u.searchParams.get("q"));
console.log(u);
const ua: any = new U("http://b.test/");
console.log(ua);
console.log([ua], { u: ua });

console.log(new P("m=1") instanceof URLSearchParams, ua instanceof URL);
