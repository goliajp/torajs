// Request reached through the global object, refused by
// structuredClone (a platform object that is not serializable, so a
// DataCloneError), and its readers on a request without a body, which
// answer an empty body and leave bodyUsed false (Fetch §5.4 "consume
// body"). bun 1.4.4 gives the constructor a length of 0, where WebIDL
// counts its one required argument; the expected output follows WebIDL.
const R = globalThis.Request;
const r = new R("http://a/b");
console.log(r instanceof Request, typeof Request, Request.name, Request.length);
try {
  structuredClone(r);
} catch (e) {
  console.log((e as Error).name);
}
r.arrayBuffer().then((b) => {
  console.log(b.byteLength, r.bodyUsed);
  return r.bytes();
}).then((b) => {
  console.log(b.length, r.bodyUsed);
  return r.json();
}).catch((e) => {
  console.log((e as Error).name, r.bodyUsed);
  const c = r.clone();
  console.log(c.url, c !== r, c.method);
});
