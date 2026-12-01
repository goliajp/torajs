// An `any` argument for a Map parameter of a function value read out of
// an array runs the typed body for a Map and the all-`any` body for an
// object with a `get` method.
type OpM = (m: Map<string, number>) => number;
const implM: OpM = (m: Map<string, number>) => (m.get("a") as number) + 1;
function opTop(m: Map<string, number>) { return m.size * 100; }
function user(fs: OpM[], v: any) { const op = fs[0]; return op(v); }
console.log(user([implM], new Map([["a", 1]])), user([implM], { get: (k: string) => 41 }));
console.log(opTop(new Map([["a", 1]])));
