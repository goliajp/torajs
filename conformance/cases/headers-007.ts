// Headers read through the global object and extended by a subclass,
// whose implicit constructor hands its init on
class Tagged extends Headers {
  tag(): string {
    return "tagged:" + (this.get("x") ?? "none");
  }
}
const t = new Tagged({ X: "1" });
console.log(t.tag(), t instanceof Headers, Object.prototype.toString.call(t));
t.append("x", "2");
console.log(t.tag(), JSON.stringify([...t]));

const G = globalThis.Headers;
const g = new G([["k", "v"]]);
console.log(g.get("K"), typeof globalThis.Headers, "Headers" in globalThis);
