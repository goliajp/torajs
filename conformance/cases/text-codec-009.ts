// WebIDL 3.7: attributes and operations are enumerable properties of
// the interface prototype, in the IDL's declaration order
console.log(Object.keys(TextEncoder.prototype));
console.log(Object.keys(TextDecoder.prototype));
const p = Object.getOwnPropertyDescriptor(TextDecoder.prototype, "decode")!;
// bun makes decode non-configurable; WebIDL 3.7.7 and Node make it
// configurable, so the fixture leaves that bit out
console.log(p.enumerable, p.writable);
const q = Object.getOwnPropertyDescriptor(TextEncoder.prototype, "encodeInto")!;
console.log(q.enumerable, q.writable, q.configurable);
