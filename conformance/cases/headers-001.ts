// Headers constructed from each form of HeadersInit (Fetch §5.2): none,
// a record, a sequence of pairs and another Headers; names compare
// without regard to case and read back lowercased
const empty = new Headers();
console.log(empty.has("a"), empty.get("a"), [...empty].length);

const rec = new Headers({ "Content-Type": "text/plain", "X-Two": "2" });
console.log(rec.get("content-type"), rec.get("CONTENT-TYPE"), rec.has("x-TWO"));
console.log(JSON.stringify([...rec]));

const seq = new Headers([
  ["Accept", "a"],
  ["accept", "b"],
  ["X-One", "1"],
]);
console.log(seq.get("Accept"), seq.get("x-one"), seq.get("missing"));
console.log(JSON.stringify([...seq]));

const copy = new Headers(seq);
seq.set("x-one", "changed");
console.log(copy.get("x-one"), seq.get("x-one"), copy.get("accept"));
console.log(JSON.stringify([...copy.keys()]));

const fromMap = new Headers(new Map([["k", "v"], ["K2", "w"]]));
console.log(JSON.stringify([...fromMap.entries()]));

const numbers = new Headers({ n: 1 as any, b: true as any });
console.log(numbers.get("n"), numbers.get("b"));
