// FormData's entry list: append / set / get / getAll / has / delete,
// the iterators and forEach, string conversion of a value, and the
// argument errors. No Blob is read here, so every value is a string.
// There is no form element: bun 1.4.4 accepts `new FormData({})`, the
// standard's HTMLFormElement conversion is a TypeError, which the
// expected output follows.
const fd = new FormData();
fd.append("a", "1");
fd.append("b", "x");
fd.append("a", "2");
console.log(fd.get("a"), fd.getAll("a").join(","), fd.has("b"), fd.has("z"), fd.get("z"));
fd.set("a", "3");
console.log([...fd.keys()].join(","), [...fd.values()].join(","));
fd.append("c", "4");
fd.append("a", "5");
fd.set("a", "6");
console.log([...fd.entries()].map((e) => e[0] + "=" + e[1]).join("&"));
fd.delete("b");
for (const [k, v] of fd) console.log("iter", k, v);
fd.forEach((v, k, p) => console.log("each", k, v, p === fd));
fd.append("n", 42 as any);
console.log(typeof fd.get("n"), fd.get("n"));
console.log(Object.prototype.toString.call(fd), fd instanceof FormData);
try {
  (fd as any).append("x");
} catch (e: any) {
  console.log("one argument", e.name);
}
try {
  (fd as any).append("x", "y", "z");
} catch (e: any) {
  console.log("file name with a string", e.name);
}
try {
  new (FormData as any)({});
} catch (e: any) {
  console.log("form argument", e.name);
}
console.log([...fd].length);
