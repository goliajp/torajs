// no read through the global object: the program keeps its class, the
// thrown value is the built-in one and names itself by the global name
class DOMException {
  mine = 1;
}
const c = new AbortController();
c.abort();
const r: any = c.signal.reason;
console.log(r instanceof DOMException, r instanceof Error, r.name, r.code, Object.prototype.toString.call(r), new DOMException().mine);
console.log(r.constructor.name, Object.getPrototypeOf(r).constructor.name, DOMException.name);
