class A { x = 1; static s(): string { return "s"; } static t = 2; static { A.t = 3; } m(): string { return "A"; } get p(): number { return 1; } }
class B extends A { m(): string { return "B" + super.m(); } }
function f(n: number = 1): number { return n + 1; }
function* g(): Generator<number> { function* inner(): Generator<number> { yield 1; } yield* inner(); }
async function h(): Promise<number> { return 1; }
const xs: A[] = [new A(), new B()];
const used = [xs.map((x) => x.m()).join(","), [1].map(f)[0], [...g()][0], A.s(), A.t, new A().p].join(" ");
h();
function __nestedgen_f_g_0(): string { return "user"; }
console.log(used, __nestedgen_f_g_0());
