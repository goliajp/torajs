// Async methods with defaults, object-literal and class, called through
// the receiver and as detached values.
const o = { async a(x = 4) { return x + 1; }, async b(x = 4, y = "z") { return y + x; } };
class C { async t(x = 1) { return x + 1; } }
async function main() {
  console.log(await o.a(), await o.a(2), await o.a(undefined));
  const h = o.a;
  console.log(await h(), await h(10));
  const b = o.b;
  console.log(await b(), await b(1), await b(1, "q"));
  const m = new C().t;
  console.log(await m(), await m(8), await new C().t());
}
main();
