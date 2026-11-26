function mk(k: number): any[] {
  class E extends Error {
    #p = k;
    get p(): number { return this.#p; }
    static has(o: any): boolean { return #p in o; }
  }
  return [new E("m").p, E.has(new E("m")), E.has(new Error("x"))];
}
console.log(mk(3).join(" "));
const B: any = Error;
class F extends B { #q = 4; q(): number { return this.#q; } }
console.log(new F("m").q());
