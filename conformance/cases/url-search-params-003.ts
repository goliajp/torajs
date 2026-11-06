// a URL's searchParams in a program that never names URLSearchParams
const u = new URL("https://example.com/?a=1&b=2");
const sp = u.searchParams;
console.log(sp.get("a"), sp.getAll("b"), sp.size);
sp.set("a", "x y");
console.log(u.search);
u.search = "c=3";
console.log(sp.has("a"), sp.get("c"));
console.log(sp);
console.log({ u: u.href, sp });
