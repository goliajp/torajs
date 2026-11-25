class UE extends Error {
  constructor(m: string) { super(m); }
}
function make(k: number): any {
  class E extends UE {
    get k(): number { return k; }
  }
  return new E("m");
}
const e: any = make(7);
console.log(e.k, e.message, e instanceof UE, (Error as any).isError(e), String(e));
