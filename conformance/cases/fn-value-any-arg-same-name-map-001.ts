// A local binding named like a top-level function holds the function
// value it is bound to: an `any` argument for its Map parameter goes
// through that value's boxed entry, never to the declaration.
type OpM = (m: Map<string, number>) => number;
const implM: OpM = (m: Map<string, number>) => (m.get("a") as number) + 1;
function op(m: Map<string, number>) { return m.size * 100; }
function user(fs: OpM[], v: any) { const op = fs[0]; return op(v); }
console.log(user([implM], new Map([["a", 1]])), user([implM], { get: (k: string) => 41 }));
console.log(op(new Map([["a", 1]])));
