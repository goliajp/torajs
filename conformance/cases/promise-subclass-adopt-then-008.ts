// finally rejected leg on a subclass (subclass-reject-count shape)
let count = 0;
class FooPromise extends Promise<any> {
  constructor(executor: any) {
    count++;
    super(executor);
  }
}
FooPromise.reject()
  .finally(() => {})
  .then(
    () => {},
    () => console.log("reject count", count),
  )
  .then(() => {});
