// finally on a subclass: constructions per §27.2.5.3 (test262 subclass-resolve-count shape)
let count = 0;
class FooPromise extends Promise<any> {
  constructor(executor: any) {
    count++;
    super(executor);
  }
}
FooPromise.resolve()
  .finally(() => {})
  .then(() => console.log("resolve count", count))
  .then(() => {});
