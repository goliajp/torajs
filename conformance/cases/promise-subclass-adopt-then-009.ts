// combinators: each subclass element is resolved into a fresh %Promise% through its own then
let n = 0;
class F extends Promise<any> {
  constructor(executor: any) {
    super(executor);
    n++;
  }
}
const a = F.resolve(1);
const b = F.resolve(2);
const before = n;
Promise.all([a, b]).then((v: any) => console.log("all", v.join(","), n - before));
Promise.race([F.resolve(3)]).then((v: any) => console.log("race", v, n - before));
