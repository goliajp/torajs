// Overrides whose defaults differ, in the shapes besides a plain typed
// instance method: unannotated parameters, async methods, a method
// that calls super, generic classes and defaults past a given argument.
class A {
  f(x = 1, y = "a") {
    return x + y;
  }
  async g(n: number = 2): Promise<number> {
    return n * 10;
  }
  h(v: number = 3): number {
    return v;
  }
}
class B extends A {
  f(x = 7, y = "b") {
    return x + y;
  }
  async g(n: number = 4): Promise<number> {
    return n * 100;
  }
  h(v: number = 30): number {
    return super.h() + super.h(v) + v;
  }
}
const items: A[] = [new A(), new B()];
for (const it of items) {
  console.log(it.f(), it.f(5), it.f(undefined, "z"), it.h(), it.h(1));
}
async function run(): Promise<void> {
  for (const it of items) console.log(await it.g(), await it.g(1));
}
run().then(() => {
  const loose: any = items[1];
  console.log(loose.h(), loose.f());
  const hv = items[1].h;
  console.log(hv.call(items[1]));
});

class Box<T> {
  put(v: T, n: number = 1): string {
    return "box" + n;
  }
}
class BigBox<T> extends Box<T> {
  put(v: T, n: number = 9): string {
    return "big" + n;
  }
}
const bs: Box<string>[] = [new Box<string>(), new BigBox<string>()];
for (const b of bs) console.log(b.put("s"), b.put("s", 2));
