class UE extends Error {
  constructor(m: string) {
    super(m);
  }
}
const B: any = UE;
class E extends B {}
console.log("defined");
const e: any = new E("m");
console.log("constructed", e instanceof E, e instanceof UE, e instanceof Error, e.message);
