// the reader constructor has one parameter: further arguments are ignored and never read
function noisy(label: string, key: string, value: any): any {
  const o: any = {};
  Object.defineProperty(o, key, {
    get(): any {
      console.log("read", label, key);
      return value;
    },
  });
  return o;
}

const RC: any = ReadableStreamDefaultReader;
console.log("length", RC.length);
const s1 = new ReadableStream();
const r1: any = new RC(s1, Symbol("k"), noisy("symbol-key", "mode", "byob"));
console.log("symbol-key", r1 instanceof ReadableStreamDefaultReader, s1.locked);
const s2 = new ReadableStream();
const r2: any = new RC(s2, undefined, { mode: "byob" });
console.log("no-key", r2 instanceof ReadableStreamDefaultReader, s2.locked);
try {
  new RC({}, undefined, noisy("foreign", "mode", undefined));
  console.log("foreign returned");
} catch (e: any) {
  console.log("foreign sync", e instanceof TypeError);
}
