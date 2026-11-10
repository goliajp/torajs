// A handler on a promise whose settled type is written as a class with
// a private name gets its parameter typed as that class: only objects
// the class constructed carry the private name, so whatever settles
// the promise has the class's layout. Through a function's return type
// and through an annotated binding, on either leg of then and through
// a chain.

class Box {
  #v: number;
  constructor(v: number) {
    this.#v = v;
  }
  get v(): number {
    return this.#v;
  }
  twice(): number {
    return this.#v * 2;
  }
}

class Tagged extends Box {
  #tag: string;
  constructor(v: number, tag: string) {
    super(v);
    this.#tag = tag;
  }
  get tag(): string {
    return this.#tag;
  }
}

function make(n: number): Promise<Box> {
  return Promise.resolve(n > 9 ? new Tagged(n, "t") : new Box(n));
}

function fail(): Promise<Box> {
  return Promise.reject(new Error("no box"));
}

const held: Promise<Box> = make(3);

async function main(): Promise<void> {
  await make(1).then((b) => console.log(b.v, b.twice()));
  await held.then((b) => b.v).then((n) => console.log(n + 1));
  await make(2).then(
    (b) => console.log("fulfilled", b.v),
    (e) => console.log("rejected", e.message),
  );
  await fail().then(
    (b) => console.log("fulfilled", b.v),
    (e) => console.log("rejected", e.message),
  );
  const n = await make(4)
    .then((b) => b.twice())
    .catch(() => -1);
  console.log(n);
  await make(12).then((b) => console.log(b.v, b instanceof Tagged, b instanceof Box));
}

main();
