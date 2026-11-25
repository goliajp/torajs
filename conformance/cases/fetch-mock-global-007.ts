// A bare `fetch = v` writes the global object's property, so a probe
// through a cast sees the value written, here no function.
fetch = 5 as any;
const f: any = fetch;
console.log(f, typeof (globalThis as any).fetch);
