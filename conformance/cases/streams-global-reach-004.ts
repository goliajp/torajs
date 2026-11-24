// A computed key off globalThis reaches TransformStream beside a compression stream.
const k = "Transform" + "Stream";
console.log(typeof (globalThis as any)[k], typeof new CompressionStream("gzip").readable);
