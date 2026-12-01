// An `any` argument that holds no promise, into a Promise<number>
// parameter of a function value: the body awaits the value as
// passed (`await 5` is 5).
type Op = (p: Promise<number>) => Promise<number>;
async function op(p: Promise<number>) { return (await p) * 100; }
const impl: Op = async (p: Promise<number>): Promise<number> => { const v: number = await p; return v + 1; };
function user(fs: Op[], v: any) { const op = fs[0]; return op(v); }
user([impl], 5).then((r) => console.log(r, op(Promise.resolve(3)) instanceof Promise));
