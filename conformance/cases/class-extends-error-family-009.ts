function make(k: number): any {
  class E extends Error {
    get k(): number { return k; }
  }
  return new E("m");
}
const e: any = make(7);
console.log(e.k, e.message, e instanceof Error, (Error as any).isError(e), String(e));
