// What console.log prints for a Blob and a File, bun's form: the size
// after the class name (0 KB, a byte count below 512, else KB / MB with
// one or two decimals), then the type and, for a file, the name and a
// lastModified other than 0, at any depth.
// The .expected follows the spec where bun 1.4.4 does not: bun adds
// ";charset=utf-8" to the type of a blob or file built from a string
// (File API §3.1 step 3 keeps the type given).
console.log(new Blob([]));
console.log(new Blob(["x"]));
console.log(new Blob(["hi", new Uint8Array([65, 66])], { type: "text/plain" }));
console.log(new Blob([], { type: "a/b" }));
for (const n of [511, 512, 999, 1000, 1536, 2995, 10240, 1048576]) {
  console.log(new Blob([new Uint8Array(n)]));
}
console.log(new File(["abc"], "a.txt", { type: "text/plain", lastModified: 5 }));
console.log(new File([], "x", { lastModified: 0 }));
console.log(new File(["12"], 'q"é', { lastModified: -5 }));
console.log([new Blob(["a"]), new Blob(["b"])]);
console.log({ a: new Blob([]), b: 1 });
console.log({ deep: { deeper: { deepest: new Blob(["a"], { type: "t" }) } } });
console.log([[new File(["z"], "z", { lastModified: 9 })]]);
const held: any = new Blob(["a"], { type: "t" });
console.log(held, "after");
