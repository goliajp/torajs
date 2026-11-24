// A read of an injected name off the global object through a cast, as
// a value, reads the built-in.
const blob: any = (globalThis as any).Blob;
console.log("Blob", typeof blob, typeof blob.prototype.text);
const event: any = (globalThis as any).Event;
console.log("Event", typeof event, new event("x").type);
const response: any = (globalThis as any).Response;
console.log("Response", typeof response, typeof response.prototype.json);
const url: any = (globalThis as any).URL;
console.log("URL", typeof url, new url("http://a/b").pathname);
const encoder: any = (globalThis as any).TextEncoder;
console.log("TextEncoder", typeof encoder, new encoder().encode("hi").length);
const domException: any = (globalThis as any).DOMException;
console.log("DOMException", typeof domException, new domException("m", "AbortError").name);
const atobFn: any = (globalThis as any).atob;
console.log("atob", typeof atobFn, atobFn("aGk="));
const cryptoObj: any = (globalThis as any).crypto;
console.log("crypto", typeof cryptoObj, typeof cryptoObj.randomUUID);
const fetchFn: any = (globalThis as any).fetch;
console.log("fetch", typeof fetchFn);
