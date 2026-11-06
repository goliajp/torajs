// §8.6.2 / §9.1.1.1: a parameter default runs while its own parameter
// and every later one are uninitialized, so any reference to them the
// default itself evaluates raises a ReferenceError, not just a bare
// read: an operand, a short-circuit compound assignment, an update, a
// plain write (after its value), a typeof.

var b = 100;
var log: string[] = [];

function probe(tag: string, fn: () => any): void {
  try {
    fn();
    console.log(tag, "no throw");
  } catch (e) {
    console.log(tag, (e as Error).name);
  }
}

probe("and=", () => ((a = (b &&= 0), b) => a)());
probe("or=", () => ((a = (b ||= 0), b) => a)());
probe("nullish=", () => ((a = (b ??= 0), b) => a)());
probe("operand", () => ((a = 1 + b, b) => a)());
probe("self-plus", () => ((x = x + 1) => x)());
probe("short-circuit", () => ((a = (true && b), b) => a)());
probe("ternary", () => ((a = (false ? 0 : b), b) => a)());
probe("call-arg", () => ((a = String(b), b) => a)());
probe("member", () => ((a = b.length, b) => a)());
probe("update", () => ((a = b++, b) => a)());
probe("plus=", () => ((a = (b += 1), b) => a)());
probe("typeof", () => ((a = typeof b, b) => a)());

// a write evaluates its value before it raises
probe("write", () =>
  ((a = (b = (log.push("value"), 0)), b) => a)(),
);
console.log(log.join(","));

// a branch not taken never reaches the reference
console.log(((a = (false && b), b) => a)());
console.log(((a = (true || b), b) => a)());

// every function form
function decl(a = (b &&= 0), b?: any) {
  return a;
}
probe("decl", () => decl());
const fnexpr = function (a = (b ||= 0), b?: any) {
  return a;
};
probe("fnexpr", () => fnexpr());
class K {
  m(a = (b ??= 0), b?: any) {
    return a;
  }
  static s(x: any = x + 1) {
    return x;
  }
}
probe("method", () => new K().m());
probe("static", () => K.s());
function* gen(a = (b &&= 0), b?: any) {
  yield a;
}
probe("generator", () => gen());

// an async function rejects instead of throwing
async function asy(a = (b &&= 0), b?: any) {
  return a;
}
asy().then(
  () => console.log("async resolved"),
  (e) => console.log("async", (e as Error).name),
);

// a supplied argument never runs the default
console.log(decl(5), fnexpr(6), new K().m(7), K.s(8));
console.log(((a = (b &&= 0), b) => a)(9));

// an earlier parameter and an outer name stay readable
console.log(((a = 1, c = a + b) => c)());
