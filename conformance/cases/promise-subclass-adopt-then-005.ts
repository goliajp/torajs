// async functions awaiting and returning a subclass promise
let n = 0;
class F extends Promise<any> {
  constructor(executor: any) {
    super(executor);
    n++;
  }
}
async function a(): Promise<any> {
  return F.resolve(5);
}
async function b(): Promise<any> {
  const v = await F.resolve(6);
  return v;
}
a()
  .then((v: any) => console.log("async return", v, n))
  .then(() => b())
  .then((v: any) => console.log("await", v, n));
