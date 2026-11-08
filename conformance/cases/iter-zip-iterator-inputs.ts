// a builtin iterator is iterable (its @@iterator returns itself), so
// zip takes one as the iterables list, as an element, and as the
// padding; a TypedArray iterates its values
function show(label: string, f: () => any) {
  try {
    console.log(label, JSON.stringify(f()));
  } catch (e) {
    console.log(label, "throws", (e as any).constructor.name);
  }
}
const rows = (it: any) => [...it];
show("array iter list", () => rows(Iterator.zip([[1, 2], [3, 4]].values())));
show("array iter element", () => rows(Iterator.zip([[1, 2].values(), [3, 4]])));
show("map iter list", () => rows(Iterator.zip(new Map([["a", [1]], ["b", [2]]]).values())));
show("set iter element", () => rows(Iterator.zip([new Set([5, 6]).values(), [7, 8]])));
show("string iter element", () => rows(Iterator.zip(["xy"[Symbol.iterator](), [1, 2]])));
show("generator list", () =>
  rows(
    Iterator.zip(
      (function* () {
        yield [1];
        yield [2, 3];
      })(),
      { mode: "longest" },
    ),
  ),
);
show("helper list", () => rows(Iterator.zip([[1], [2]].values().map((x) => x))));
show("helper element", () => rows(Iterator.zip([[1, 2].values().map((x) => x * 10)])));
show("padding array iter", () =>
  rows(Iterator.zip([[1], [2, 3]], { mode: "longest", padding: [0, 9].values() })),
);
show("padding typed array", () =>
  rows(Iterator.zip([[1], [2, 3]], { mode: "longest", padding: new Int8Array([4, 5]) })),
);
show("padding map iter", () =>
  rows(Iterator.zip([[1], [2, 3]], { mode: "longest", padding: new Map([[1, 2]]).keys() })),
);
show("typed array element", () => rows(Iterator.zip([new Uint8Array([1, 2]), ["a", "b"]])));
show("keyed padding", () =>
  rows(Iterator.zipKeyed({ a: [1], b: [2, 3] }, { mode: "longest", padding: { a: 7 } })),
);
show("from typed array", () => rows(Iterator.from(new Uint16Array([8, 9]))));
show("flatMap typed array", () => rows([1, 2].values().flatMap((x) => new Int8Array([x, -x]))));
show("plain object list", () => rows(Iterator.zip({} as any)));
show("number element", () => rows(Iterator.zip([1 as any])));
