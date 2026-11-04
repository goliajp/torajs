// two classes of one shape, each with its own type parameter: the
// expected union's member the instance is binds the parameter, so `new
// Zed()` is a `Zed<number>` though `Aa<string>` fits its shape as well
class Aa<U> {
  x!: U;
}
class Zed<T> {
  x!: T;
}
const v: Aa<string> | Zed<number> = new Zed();
console.log(v instanceof Zed, v instanceof Aa);
if (v instanceof Zed) {
  v.x = 41;
  console.log(v.x + 1, typeof v.x);
}
