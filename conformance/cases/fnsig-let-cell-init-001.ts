// A const with a function-type annotation keeps a closure value it is
// given through a cast, a comma, an assignment or a nested choice, and
// calling it runs that closure with its captured state.
type F = (s: string) => boolean;

const top: F = (s) => s.length > 1;
const topCast: F = top as F;
const topComma: F = (0, top);
function makeTop(): F {
  return (s) => s === "mk";
}
const topCall: F = (1, makeTop());
console.log(topCast("ab"), topCast("a"), topComma("ab"), topCall("mk"), topCall("x"));

function named(s: string): boolean {
  return s === "n";
}

function run(tag: string, flag: boolean): void {
  const k: F = (s) => s === tag;
  const k2: F = (s) => s !== tag;
  const a: F = k as F;
  const b: F = (0, k);
  const c: F = k as unknown as F;
  let x: F = (s) => false;
  const d: F = (x = k);
  const e: F = flag ? (0, k) : k2;
  const f: F = (0, k as F) ?? k2;
  const g: F = k && (1, k2);
  const h: F = named as F;
  const i: F = (0, named);
  const j: F = flag ? k : (named as F);
  console.log(a(tag), b("no"), c(tag), d(tag), x(tag));
  console.log(e(tag), f(tag), g(tag), h("n"), i("m"), j(tag));
}
run("t", true);
run("u", false);
