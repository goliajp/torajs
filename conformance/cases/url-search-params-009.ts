// a subclass constructor hands its own argument to super
class R extends URLSearchParams {
  constructor(o: Record<string, string>) {
    super(o);
  }
}
console.log(new R({ a: "1", b: "2" }).toString());
class S extends URLSearchParams {
  constructor(o: { a: string; b: string }) {
    super(o);
  }
}
console.log(new S({ b: "1", a: "2" }).toString());
class T extends URLSearchParams {
  tag: string;
  constructor(o: any) {
    super(o);
    this.tag = "t";
  }
  first(): string | null {
    return this.get("a");
  }
}
const anyRec: any = { a: "1", n: 5 };
const t = new T(anyRec);
console.log(t.toString(), t.first(), t.tag);
const anyPairs: any = [["a", "p"], ["c", "d"]];
console.log(new T(anyPairs).toString());
console.log(new T("a=s&e").toString());
console.log(new T(undefined).toString() === "");
for (const [k, v] of new T({ x: "1", y: "2" }).entries()) {
  console.log(k, v);
}
try {
  new T([["a"]]);
} catch (e) {
  console.log("not a pair", e instanceof TypeError);
}
class U extends URLSearchParams {
  constructor(o: string[][]) {
    super(o);
  }
}
console.log(new U([["u", "v w"]]).toString());
