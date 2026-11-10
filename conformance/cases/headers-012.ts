// the operations take ByteString arguments (Fetch §5.2), which WebIDL
// converts with ToString before the steps run (§3.2.10): a call through
// an any receiver may pass numbers, booleans, objects or a symbol, and
// the arguments convert in order
const h: any = new Headers();
h.append(1, 2);
console.log(h.get("1"), typeof h.get("1"));
h.set("x", true);
console.log(h.get("x"), h.has(1), h.get(1));
h.append({ toString: () => "obj", valueOf: () => "num" }, { toString: () => " v " });
console.log(h.get("obj"));
h.delete(1);
console.log(h.has("1"), JSON.stringify([...h]));
const order: string[] = [];
const tag = (s: string) => ({
  toString() {
    order.push(s);
    return s;
  },
});
h.set(tag("n"), tag("v"));
console.log(JSON.stringify(order), h.get("n"));
try {
  h.append(Symbol("s"), "v");
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
console.log(h.has(null), h.get(undefined));
const typed = new Headers();
typed.append("Content-Type", "text/plain");
console.log(typed.get("content-type"));
