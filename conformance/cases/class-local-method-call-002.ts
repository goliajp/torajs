// the same shape inside a static method, and a static factory that
// builds an instance and calls its methods before returning it
class Headers {
  keys: string[] = [];
  has(k: string): boolean {
    return this.keys.indexOf(k) >= 0;
  }
  set(k: string): void {
    this.keys.push(k);
  }
}
class Resp {
  headers: Headers = new Headers();
  static json(body: string, status: number): Resp {
    const r = new Resp();
    if (!r.headers.has("content-type")) {
      r.headers.set("content-type");
    }
    return r;
  }
  static count(tag: string): number {
    const h = new Headers();
    h.set(tag);
    return h.has(tag) ? 1 : 0;
  }
}
const r = Resp.json("{}", 200);
console.log(r.headers.has("content-type"), r.headers.keys.length);
console.log(Resp.count("x"));
