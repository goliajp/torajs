// A Promise<any> argument into a Promise<number> parameter, through
// a const alias of a local that shares a top-level function's name.
type Op = (p: Promise<number>) => Promise<number>;
async function op(p: Promise<number>) { return (await p) * 100; }
const impl: Op = async (p: Promise<number>): Promise<number> => { const v: number = await p; return v + 1; };
function user(fs: Op[], v: Promise<any>) { const op = fs[0]; const q = op; return q(v); }
user([impl], Promise.resolve(1) as any).then((r) => console.log(r, op(Promise.resolve(3)) instanceof Promise));
