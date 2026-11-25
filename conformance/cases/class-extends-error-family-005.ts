const B: any = (globalThis as any).DOMException;
class E extends B {
  constructor() {
    console.log("before super");
    super("m", "AbortError");
    console.log("after super");
  }
}
const e: any = new E();
console.log("constructed", e.name, e.message, e.code);
