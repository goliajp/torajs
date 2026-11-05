// Iterator.zipKeyed takes every own enumerable key, string or symbol,
// reading each descriptor when the walk reaches it, leaves out keys
// whose value is undefined, and yields null-prototype rows
const sym = Symbol("s");
const hidden: any = { a: [1, 2] };
Object.defineProperty(hidden, "h", { value: [9], enumerable: false });
hidden.u = undefined;
hidden[sym] = [3, 4];

const it = Iterator.zipKeyed(hidden);
for (const row of it as any) {
  console.log(
    Object.getPrototypeOf(row) === null,
    JSON.stringify(Reflect.ownKeys(row).map(String)),
    row.a,
    row[sym],
  );
}

// a getter that deletes a later key or adds a new one: the deleted key is
// skipped, the added one was not in the key list
const log: string[] = [];
const live: any = {
  get a() {
    log.push("get a");
    delete live.b;
    return [1];
  },
  get b() {
    log.push("get b");
    return [2];
  },
  get c() {
    log.push("get c");
    live.d = [4];
    return [3];
  },
};
console.log(JSON.stringify([...(Iterator.zipKeyed(live) as any)].map((r: any) => Object.keys(r))));
console.log(log.join(","));

// an array's index keys
const rows = [...(Iterator.zipKeyed([[1, 2], [3, 4]]) as any)];
console.log(rows.length, rows[0][0], rows[0][1], rows[1][0], rows[1][1]);

// longest: padding is read per kept key, symbols included
const pad: any = { b: "pb" };
pad[sym] = "ps";
const src: any = { b: [1, 2] };
src[sym] = [5];
for (const row of Iterator.zipKeyed(src, { mode: "longest", padding: pad }) as any) {
  console.log(row.b, row[sym]);
}

// a throwing getter closes the columns opened so far, last to first
{
  const closed: string[] = [];
  const col = (name: string) => ({
    next() {
      return { done: false, value: 0 };
    },
    return() {
      closed.push(name);
      return {};
    },
  });
  const obj: any = {
    x: col("x"),
    y: col("y"),
    get z() {
      throw new RangeError("z");
    },
  };
  try {
    Iterator.zipKeyed(obj);
  } catch (e) {
    console.log((e as any).constructor.name, closed.join(","));
  }
}
