// header names must be tokens and values header values (Fetch §2.2):
// a value loses its leading and trailing HTTP whitespace (tab, LF, CR,
// space) first, then NUL, LF or CR left in it is a TypeError, and so is
// any code unit above 0xFF in either (WebIDL ByteString)
function tryIt(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
const h = new Headers();
tryIt("empty name", () => h.append("", "v"));
tryIt("space in name", () => h.append("a b", "v"));
tryIt("colon in name", () => h.append("a:b", "v"));
tryIt("token chars", () => h.append("!#$%&'*+-.^_`|~09azAZ", "v"));
tryIt("name above 0xff", () => h.append("café", "v"));
tryIt("name above 0xff 2", () => h.set("Ā", "v"));
tryIt("NUL inside", () => h.append("x", "a\u0000b"));
tryIt("LF inside", () => h.append("x", "a\nb"));
tryIt("CR inside", () => h.append("x", "a\rb"));
tryIt("value latin1", () => h.append("latin", "café"));
tryIt("value above 0xff", () => h.append("x", "Ā"));
tryIt("get bad name", () => h.get("a b"));
tryIt("has bad name", () => h.has("(x)"));
tryIt("delete bad name", () => h.delete("a\u0000"));
tryIt("set bad value", () => h.set("x", "a\nb"));
tryIt("init bad name", () => new Headers({ "bad name": "v" }));
tryIt("init bad value", () => new Headers([["a", "x\ry"]]));

h.append("pad", " \t\r\n value with  inner\ttab \n\t ");
console.log(JSON.stringify(h.get("pad")));
h.set("pad", "\n\r\t ");
console.log(JSON.stringify(h.get("pad")));
h.append("crlf", "\r\nedge\r\n");
console.log(JSON.stringify(h.get("crlf")));
console.log(JSON.stringify(h.get("latin")), h.get("latin")!.length);
console.log(JSON.stringify([...h.keys()]));
