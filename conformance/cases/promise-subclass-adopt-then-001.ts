let n = 0;
class F extends Promise<any> {
  constructor(executor: any) {
    super(executor);
    n++;
  }
}
F.resolve(0)
  .then(() => F.resolve(1))
  .then((v: any) => console.log("subclass return", v, n));
