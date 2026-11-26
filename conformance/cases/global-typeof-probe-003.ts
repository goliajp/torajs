// The global object escapes into a binding, which writes the property
// the probe then asks about.
const g: any = globalThis;
g.Blob = 1;
console.log(typeof (globalThis as any).Blob);
