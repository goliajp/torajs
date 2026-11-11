// Blob's type (File API §3.1 step 3): kept lowercased when every
// character is in U+0020 to U+007E, else the empty string; the options
// are a dictionary (null and undefined are an empty one, a primitive is
// a TypeError, members read endings then type), endings takes only
// "transparent" or "native", and the parts must be iterable.
// The .expected follows the spec where bun 1.4.4 does not: bun adds
// ";charset=utf-8" to the type of a blob built from a string, takes a
// type that is not a string as "" (a DOMString member is ToString of the
// value, WebIDL §3.2.10), accepts a primitive as the options (a
// dictionary conversion of one is a TypeError, §3.2.18), does not check
// the endings value (an enumeration, §3.2.19), and reads only type, not
// endings then type (dictionary members convert in lexicographic order).
function err(f: () => any): string {
  try {
    f();
    return "no error";
  } catch (e: any) {
    return e instanceof TypeError ? "TypeError" : "other";
  }
}
const types = ["text/plain", "TEXT/Plain; Charset=UTF-8", "aé", "a\tb", " x ", "~", "", "\u007f"];
for (const t of types) {
  console.log(JSON.stringify(t), JSON.stringify(new Blob([], { type: t }).type));
}
console.log(JSON.stringify(new Blob([], { type: 42 as any }).type));
console.log(JSON.stringify(new Blob([], null as any).type), JSON.stringify(new Blob([], {}).type));
console.log(err(() => new Blob([], 1 as any)), err(() => new Blob([], "x" as any)));
console.log(err(() => new Blob([], { endings: "crlf" as any })));
console.log(err(() => new Blob(1 as any)), err(() => new Blob({} as any)), err(() => new Blob("ab" as any)));
console.log(err(() => new Blob([Symbol("s") as any])));
const order: string[] = [];
new Blob([], {
  get type(): string {
    order.push("type");
    return "";
  },
  get endings(): string {
    order.push("endings");
    return "native";
  },
} as any);
console.log(order.join(","));
