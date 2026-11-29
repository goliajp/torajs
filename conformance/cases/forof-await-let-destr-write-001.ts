// A `for await` `let` head's destructured names are mutable bindings.
async function main() {
  const src = [Promise.resolve([1, 2]), Promise.resolve([3, 4])];
  for await (let [a, b] of src) {
    a = a - 1;
    b = b * b;
    console.log(a, b);
  }
  type R = { k: string; n: number };
  async function* gen(): AsyncGenerator<R> {
    yield { k: "x", n: 1 };
    yield { k: "y", n: 2 };
  }
  const kept: (() => string)[] = [];
  for await (let { k, n } of gen()) {
    kept.push(() => k);
    k = k + "!";
    n += 0.5;
    console.log(k, n);
  }
  console.log(kept.map((f) => f()).join(" "));
}
main();
