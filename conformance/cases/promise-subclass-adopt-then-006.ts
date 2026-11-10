// new Promise resolved with a subclass instance; a non-callable own then
let n = 0;
class F extends Promise<any> {
  constructor(executor: any) {
    super(executor);
    n++;
  }
}
new Promise((res: any) => res(F.resolve(7))).then((v: any) => console.log("executor", v, n));
const own = Promise.resolve(8) as any;
own.then = 5;
Promise.resolve(0)
  .then(() => own)
  .then((v: any) => console.log("non-callable own then", v === own));
