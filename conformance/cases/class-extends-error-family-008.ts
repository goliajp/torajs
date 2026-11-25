class UE extends Error {
  constructor(m: string, n: string) {
    super(m);
    Object.defineProperty(this, "name", { value: n, writable: true, enumerable: false, configurable: true });
  }
}
const B: any = UE;
class E extends B {}
console.log("defined");
const e: any = new E("m", "N");
console.log("constructed", e instanceof E, e.message, e.name);
