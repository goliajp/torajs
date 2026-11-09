// HeadersInit converts as WebIDL converts the union of a sequence of
// sequences of ByteString and a record (WebIDL §3.2.24): an object with
// an @@iterator is a sequence, read once; any other object a record of
// its enumerable own keys; anything else is a TypeError, as is a pair
// that is not iterable or not of length 2 (Fetch §5.2 fill). The
// expected output is the spec's and bun's: node also takes a
// non-enumerable own key, which the record conversion skips (WebIDL
// §3.2.24, a key is read only when its descriptor is enumerable)
function tryIt(label: string, f: () => Headers): void {
  try {
    const h = f();
    console.log(label, "ok", JSON.stringify([...h]));
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
tryIt("null", () => new Headers(null as any));
tryIt("string", () => new Headers("a=b" as any));
tryIt("number", () => new Headers(1 as any));
tryIt("undefined", () => new Headers(undefined));
tryIt("short pair", () => new Headers([["a"]] as any));
tryIt("long pair", () => new Headers([["a", "b", "c"]] as any));
tryIt("pair not iterable", () => new Headers([1] as any));
tryIt("pair string", () => new Headers(["ab"] as any));
tryIt("bad iterator", () => new Headers({ [Symbol.iterator]: 1 } as any));
tryIt("symbol key", () => new Headers({ [Symbol("s")]: "v" } as any));
tryIt("symbol value", () => new Headers({ a: Symbol("s") } as any));
tryIt("byte value", () => new Headers({ a: "ā" }));

const hidden = Object.create({ inherited: "no" });
Object.defineProperty(hidden, "secret", { value: "no", enumerable: false });
hidden.shown = "yes";
tryIt("record own enumerable", () => new Headers(hidden));

const reads: string[] = [];
const iterable = {
  [Symbol.iterator]() {
    reads.push("iterator");
    let i = 0;
    return {
      next() {
        reads.push("next" + i);
        i++;
        return i <= 2 ? { done: false, value: ["k" + i, "v" + i] } : { done: true, value: undefined };
      },
    };
  },
};
tryIt("custom iterable", () => new Headers(iterable as any));
console.log(JSON.stringify(reads));

const values = { toString() { return "from toString"; } };
tryIt("object value", () => new Headers({ a: values } as any));
tryIt("array of arrays from entries", () => new Headers(Object.entries({ x: "1", y: "2" })));
