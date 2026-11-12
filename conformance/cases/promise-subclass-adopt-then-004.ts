// a redefined Promise[Symbol.species] is what the adoption job's then constructs
let made = 0;
class G extends Promise<any> {
  constructor(executor: any) {
    super(executor);
    made++;
  }
}
const p = Promise.resolve(3);
Object.defineProperty(Promise, Symbol.species, {
  get() {
    return G;
  },
  configurable: true,
});
Promise.resolve(1)
  .then(() => p)
  .then((v: any) => console.log("species", v, made));
