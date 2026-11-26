function make(k: number): any {
  class E extends DOMException {
    get k(): number { return k; }
  }
  return new E("m", "AbortError");
}
const e: any = make(7);
console.log(e.k, e.message, e.name, e.code, e instanceof DOMException, Object.prototype.toString.call(e));
console.log(Object.keys(e).join(","));
