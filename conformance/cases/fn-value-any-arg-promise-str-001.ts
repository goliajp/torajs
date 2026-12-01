// A Promise<any> that settles to a string, into a Promise<number>
// parameter of a function value: the body awaits the string it
// settles to.
type OpP = (p: Promise<number>) => Promise<number>;
async function op(p: Promise<number>) { return (await p) * 100; }
const implP: OpP = async (p: Promise<number>): Promise<number> => { const v: number = await p; return v + 1; };
function userP(fs: OpP[], v: Promise<any>) { const op = fs[0]; return op(v); }
userP([implP], Promise.resolve("a") as any).then((r) => console.log(r, op(Promise.resolve(3)) instanceof Promise));
